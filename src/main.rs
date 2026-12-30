mod config;
mod github;
mod svg;
mod theme;

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use config::load_config;
use github::GithubClient;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Parser, Debug)]
#[command(
    name = "halfguru",
    version,
    about = "Generate a neofetch-style SVG GitHub stats card"
)]
struct Cli {
    /// Path to the TOML profile config
    #[arg(long, default_value = "config/profile.toml")]
    config: PathBuf,

    /// Directory to write dark_mode.svg / light_mode.svg into
    #[arg(long, default_value = ".")]
    out_dir: PathBuf,

    /// Override the theme from the config file
    #[arg(long)]
    theme: Option<String>,

    /// Which card(s) to generate
    #[arg(long, value_enum, default_value_t = Mode::Both)]
    mode: Mode,

    /// Override the ASCII art file from the config (relative paths are from the cwd)
    #[arg(long)]
    ascii: Option<PathBuf>,

    /// Read stats from a JSON file instead of calling GitHub
    #[arg(long, value_name = "FILE")]
    stats: Option<PathBuf>,

    /// Verify existing output files are up to date without writing them
    #[arg(long)]
    check: bool,

    /// List available theme names and exit
    #[arg(long)]
    list_themes: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Mode {
    Dark,
    Light,
    Both,
}

/// Writes via a temporary file and rename so an interrupted run cannot leave a
/// truncated SVG behind.
fn write_atomic(path: &Path, content: &str) -> Result<()> {
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, content).with_context(|| format!("failed to write {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("failed to replace {}", path.display()))?;
    Ok(())
}

async fn run(cli: Cli) -> Result<()> {
    if cli.list_themes {
        for name in theme::theme_names() {
            println!("{name}");
        }
        return Ok(());
    }

    let mut config = load_config(&cli.config)?;

    if let Some(theme) = &cli.theme {
        if !theme::is_valid_theme(theme) {
            bail!(
                "unknown theme {theme:?}; valid themes: {}",
                theme::theme_names().join(", ")
            );
        }
        config.theme = theme.clone();
    }

    let ascii_path = match &cli.ascii {
        Some(path) => path.clone(),
        None => config.resolve_ascii_file(&cli.config),
    };
    config.ascii_file = ascii_path.to_string_lossy().into_owned();

    let stats = match &cli.stats {
        Some(path) => {
            let content = fs::read_to_string(path)
                .with_context(|| format!("failed to read stats file {}", path.display()))?;
            serde_json::from_str(&content)
                .with_context(|| format!("failed to parse stats file {}", path.display()))?
        }
        None => {
            let client = GithubClient::new(&config.github_user_agent)?;
            github::Stats::fetch(&client, &config.github_username).await?
        }
    };

    let mut outputs = Vec::new();
    if matches!(cli.mode, Mode::Dark | Mode::Both) {
        outputs.push((
            "dark_mode.svg",
            svg::generate_svg(&stats, &config, svg::OutputMode::Dark)?,
        ));
    }
    if matches!(cli.mode, Mode::Light | Mode::Both) {
        outputs.push((
            "light_mode.svg",
            svg::generate_svg(&stats, &config, svg::OutputMode::Light)?,
        ));
    }

    if cli.check {
        for (name, expected) in &outputs {
            let path = cli.out_dir.join(name);
            let actual = fs::read_to_string(&path)
                .with_context(|| format!("failed to read {} for --check", path.display()))?;
            if &actual != expected {
                bail!(
                    "{} is out of date; re-run without --check to regenerate",
                    path.display()
                );
            }
        }
        return Ok(());
    }

    fs::create_dir_all(&cli.out_dir).with_context(|| {
        format!(
            "failed to create output directory {}",
            cli.out_dir.display()
        )
    })?;
    for (name, content) in &outputs {
        write_atomic(&cli.out_dir.join(name), content)?;
    }

    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    run(Cli::parse()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Cli {
        Cli::try_parse_from(std::iter::once("halfguru").chain(args.iter().copied())).unwrap()
    }

    #[test]
    fn cli_defaults_are_stable() {
        let cli = parse(&[]);
        assert_eq!(cli.config, PathBuf::from("config/profile.toml"));
        assert_eq!(cli.out_dir, PathBuf::from("."));
        assert_eq!(cli.mode, Mode::Both);
        assert!(cli.theme.is_none());
        assert!(cli.ascii.is_none());
        assert!(cli.stats.is_none());
        assert!(!cli.check);
        assert!(!cli.list_themes);
    }

    #[test]
    fn cli_parses_all_flags() {
        let cli = parse(&[
            "--config",
            "other/profile.toml",
            "--out-dir",
            "out",
            "--theme",
            "nord",
            "--mode",
            "light",
            "--ascii",
            "art.txt",
            "--stats",
            "stats.json",
            "--check",
        ]);
        assert_eq!(cli.config, PathBuf::from("other/profile.toml"));
        assert_eq!(cli.out_dir, PathBuf::from("out"));
        assert_eq!(cli.theme.as_deref(), Some("nord"));
        assert_eq!(cli.mode, Mode::Light);
        assert_eq!(cli.ascii, Some(PathBuf::from("art.txt")));
        assert_eq!(cli.stats, Some(PathBuf::from("stats.json")));
        assert!(cli.check);
    }

    #[test]
    fn cli_rejects_unknown_mode() {
        assert!(Cli::try_parse_from(["halfguru", "--mode", "sepia"]).is_err());
    }

    #[test]
    fn write_atomic_writes_content_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dark_mode.svg");

        write_atomic(&path, "<svg>first</svg>").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "<svg>first</svg>");

        // Replacing an existing file works and leaves no .tmp behind.
        write_atomic(&path, "<svg>second</svg>").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "<svg>second</svg>");
        assert!(!dir.path().join("dark_mode.svg.tmp").exists());
    }

    #[tokio::test]
    async fn run_list_themes_does_not_need_config_or_token() {
        // Should succeed regardless of the (nonexistent) config path.
        let cli = Cli {
            config: PathBuf::from("definitely/not/a/config.toml"),
            out_dir: PathBuf::from("."),
            theme: None,
            mode: Mode::Both,
            ascii: None,
            stats: None,
            check: false,
            list_themes: true,
        };
        run(cli).await.unwrap();
    }
}
