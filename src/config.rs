//! Profile configuration loaded from TOML.
//!
//! See `config/profile.toml` for the schema.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const DEFAULT_ASCII_FILE: &str = "ascii.txt";
const DEFAULT_THEME: &str = "github";

#[derive(Debug, Deserialize)]
pub struct Config {
    pub name: String,
    pub birthday: String,
    #[serde(rename = "github_username")]
    pub github_username: String,
    #[serde(rename = "github_user_agent")]
    pub github_user_agent: String,
    #[serde(default = "default_ascii_file")]
    pub ascii_file: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub ascii_colors: HashMap<char, String>,
    #[serde(rename = "system")]
    pub system: SystemConfig,
    #[serde(rename = "languages")]
    pub languages: LanguagesConfig,
    #[serde(rename = "hobbies")]
    pub hobbies: HobbiesConfig,
    #[serde(rename = "contact")]
    pub contact: ContactConfig,
    #[serde(rename = "headers")]
    pub headers: HeadersConfig,
}

fn default_ascii_file() -> String {
    DEFAULT_ASCII_FILE.to_string()
}

fn default_theme() -> String {
    DEFAULT_THEME.to_string()
}

impl Config {
    /// Resolves `ascii_file` relative to the directory containing the config
    /// file when that exists, falling back to a path relative to the current
    /// working directory for backwards compatibility.
    pub fn resolve_ascii_file(&self, config_path: &Path) -> PathBuf {
        let ascii = Path::new(&self.ascii_file);
        if ascii.is_absolute() {
            return ascii.to_path_buf();
        }

        let config_dir = config_path.parent().unwrap_or_else(|| Path::new("."));
        let relative_to_config = config_dir.join(ascii);
        if relative_to_config.exists() {
            return relative_to_config;
        }
        if ascii.exists() {
            return ascii.to_path_buf();
        }
        relative_to_config
    }
}

#[derive(Debug, Deserialize)]
pub struct SystemConfig {
    pub os: String,
    pub host: String,
    pub kernel: String,
    pub ide: String,
}

#[derive(Debug, Deserialize)]
pub struct LanguagesConfig {
    pub programming: String,
    pub computer: String,
    pub real: String,
}

#[derive(Debug, Deserialize)]
pub struct HobbiesConfig {
    pub software: String,
    pub hardware: String,
}

#[derive(Debug, Deserialize)]
pub struct ContactConfig {
    #[serde(rename = "personal_email")]
    pub personal_email: String,
    #[serde(rename = "work_email")]
    pub work_email: String,
    pub linkedin: String,
}

#[derive(Debug, Deserialize)]
pub struct HeadersConfig {
    pub contact: String,
    #[serde(rename = "github_stats")]
    pub github_stats: String,
}

fn is_hex_color(s: &str) -> bool {
    let Some(hex) = s.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 3 | 6) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

fn validate(config: &Config) -> Result<()> {
    let valid_birthday = jiff::fmt::strtime::parse("%Y-%m-%d", &config.birthday)
        .ok()
        .and_then(|broken| broken.to_date().ok())
        .is_some();
    if !valid_birthday {
        bail!(
            "invalid birthday {:?}: expected a real date in YYYY-MM-DD format",
            config.birthday
        );
    }

    if !crate::theme::is_valid_theme(&config.theme) {
        bail!(
            "unknown theme {:?}; valid themes: {}",
            config.theme,
            crate::theme::theme_names().join(", ")
        );
    }

    for (ch, color) in &config.ascii_colors {
        if !is_hex_color(color) {
            bail!("invalid ascii_colors entry {ch:?} = {color:?}: expected #RGB or #RRGGBB");
        }
    }

    Ok(())
}

pub fn load_config(path: &Path) -> Result<Config> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("failed to read config file {}", path.display()))?;
    let config: Config = toml::from_str(&content)
        .with_context(|| format!("failed to parse config file {}", path.display()))?;
    validate(&config)?;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    const VALID_TOML: &str = r#"
name = "Test User"
birthday = "1990-01-01"
github_username = "testuser"
github_user_agent = "test-agent"

[system]
os = "Test OS"
host = "Test Host"
kernel = "Test Kernel"
ide = "Test IDE"

[languages]
programming = "Test Prog"
computer = "Test Comp"
real = "Test Real"

[hobbies]
software = "Test Soft"
hardware = "Test Hard"

[contact]
personal_email = "test@example.com"
work_email = "work@example.com"
linkedin = "testlinkedin"

[headers]
contact = "- Contact"
github_stats = "- Stats"
"#;

    fn load_from_str(toml_content: &str) -> Result<Config> {
        let mut temp_file = NamedTempFile::new().unwrap();
        temp_file.write_all(toml_content.as_bytes()).unwrap();
        temp_file.flush().unwrap();
        load_config(temp_file.path())
    }

    #[test]
    fn test_load_config_valid() {
        let config = load_from_str(VALID_TOML).unwrap();
        assert_eq!(config.name, "Test User");
        assert_eq!(config.birthday, "1990-01-01");
        assert_eq!(config.github_username, "testuser");
        assert_eq!(config.system.os, "Test OS");
        assert_eq!(config.languages.programming, "Test Prog");
        assert_eq!(config.theme, "github");
        assert_eq!(config.ascii_file, "ascii.txt");
    }

    #[test]
    fn resolve_ascii_file_uses_config_directory_then_falls_back() {
        let dir = tempfile::tempdir().unwrap();
        let config_dir = dir.path().join("config");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::write(config_dir.join("ascii.txt"), "OO\n").unwrap();

        let config = Config {
            ascii_file: "ascii.txt".into(),
            ..load_from_str(VALID_TOML).unwrap()
        };
        let config_path = config_dir.join("profile.toml");
        assert_eq!(
            config.resolve_ascii_file(&config_path),
            config_dir.join("ascii.txt")
        );

        let absolute_path = std::env::temp_dir().join("absolute_ascii.txt");
        let absolute = Config {
            ascii_file: absolute_path.to_string_lossy().into_owned(),
            ..load_from_str(VALID_TOML).unwrap()
        };
        assert_eq!(absolute.resolve_ascii_file(&config_path), absolute_path);
    }

    #[test]
    fn test_load_config_missing_required_field() {
        let toml_content = r#"
name = "Test User"
birthday = "1990-01-01"
github_username = "testuser"
github_user_agent = "test-agent"

[system]
os = "Test OS"
host = "Test Host"
kernel = "Test Kernel"
ide = "Test IDE"
"#;
        assert!(load_from_str(toml_content).is_err());
    }

    #[test]
    fn test_load_config_rejects_invalid_birthday() {
        let toml_content = VALID_TOML.replace("1990-01-01", "invalid-date");
        let err = load_from_str(&toml_content).unwrap_err();
        assert!(format!("{err:#}").contains("invalid birthday"), "{err:#}");
    }

    #[test]
    fn test_load_config_rejects_impossible_birthday() {
        let toml_content = VALID_TOML.replace("1990-01-01", "2024-02-30");
        let err = load_from_str(&toml_content).unwrap_err();
        assert!(format!("{err:#}").contains("invalid birthday"), "{err:#}");
    }

    #[test]
    fn test_load_config_rejects_unknown_theme() {
        let toml_content = format!("theme = \"not-a-theme\"\n{VALID_TOML}");
        let err = load_from_str(&toml_content).unwrap_err();
        assert!(format!("{err:#}").contains("unknown theme"), "{err:#}");
    }

    #[test]
    fn test_load_config_accepts_valid_ascii_colors() {
        let toml_content = format!("{VALID_TOML}\n[ascii_colors]\n\"@\" = \"#ff8800\"\n");
        let config = load_from_str(&toml_content).unwrap();
        assert_eq!(config.ascii_colors.get(&'@'), Some(&"#ff8800".to_string()));
    }

    #[test]
    fn test_load_config_rejects_invalid_ascii_color() {
        let toml_content =
            format!("{VALID_TOML}\n[ascii_colors]\n\"@\" = \"red; onload=alert(1)\"\n");
        let err = load_from_str(&toml_content).unwrap_err();
        assert!(
            format!("{err:#}").contains("invalid ascii_colors"),
            "{err:#}"
        );
    }

    #[test]
    fn test_is_hex_color() {
        assert!(is_hex_color("#fff"));
        assert!(is_hex_color("#FF8800"));
        assert!(!is_hex_color("ff8800"));
        assert!(!is_hex_color("#ff88"));
        assert!(!is_hex_color("#ff88gg"));
        assert!(!is_hex_color("#ff8800\" onload=\"x"));
    }
}
