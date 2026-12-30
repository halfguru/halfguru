//! SVG generation for neofetch-style profile cards.
//!
//! Layout: ASCII art (left) | stats column (right)
//!
//! The stats column uses CSS classes for theming:
//! - `.key` - stat labels
//! - `.value` - stat values
//! - `.cc` - connector characters (dots, parens)
//! - `.addColor` / `.delColor` - line-change additions/deletions

use crate::config::Config;
use crate::github::Stats;
use crate::theme;
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::fs;

const TEXT_TOP: i32 = 30;
const LINE_H: i32 = 20;
const ASCII_X: f32 = 15.0;
const COL_GAP: f32 = 10.0;
const RIGHT_PAD: f32 = 30.0;
const CHAR_W: f32 = 9.6;
const MIN_WIDTH: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputMode {
    Dark,
    Light,
}

/// Represents a line in the right stats column.
///
/// Special variants (Loc, Repos) have custom rendering with colored sub-parts.
enum Line {
    Header(String),
    Blank,
    Stat { key: String, value: String },
    Loc { add: u64, del: u64 },
    Repos { count: u32, contributed: u32 },
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn dots(key: &str, value: &str, width: usize) -> String {
    // A stat line renders as ". " + key + ": " + dots + value.
    let need = width.saturating_sub(2 + char_len(key) + 2 + char_len(value));
    match need {
        0 => String::new(),
        1 => " ".into(),
        2 => ". ".into(),
        n => ".".repeat(n),
    }
}

fn header(text: &str, width: usize) -> String {
    let dashes = width.saturating_sub(char_len(text) + 1);
    format!("{text} {}", "-".repeat(dashes))
}

fn age_string(birthday: &str) -> String {
    age_string_on(birthday, jiff::ZonedDateTime::now().date())
}

fn age_string_on(birthday: &str, today: jiff::civil::Date) -> String {
    use jiff::Unit;

    let Ok(broken) = jiff::fmt::strtime::parse("%Y-%m-%d", birthday) else {
        return "Unknown".into();
    };
    let Ok(birth) = broken.to_date() else {
        return "Unknown".into();
    };
    if birth > today {
        return "Unknown".into();
    }

    let Ok(span) = today.since((Unit::Year, birth)) else {
        return "Unknown".into();
    };

    let years = span.get_years();
    let months = span.get_months();
    let days = span.get_days();

    format!(
        "{} year{}, {} month{}, {} day{}",
        years,
        if years == 1 { "" } else { "s" },
        months,
        if months == 1 { "" } else { "s" },
        days,
        if days == 1 { "" } else { "s" }
    )
}

fn group_by_color(line: &str, map: &HashMap<char, String>) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let color = map.get(&chars[i]).cloned();
        let mut seg = String::from(chars[i]);

        while i + 1 < chars.len() && map.get(&chars[i + 1]) == color.as_ref() {
            seg.push(chars[i + 1]);
            i += 1;
        }

        out.push((seg, color));
        i += 1;
    }
    out
}

fn build_ascii(ascii: &str, map: &HashMap<char, String>) -> (String, usize) {
    let mut out = String::new();
    let mut max_w = 0;

    for (i, line) in ascii.lines().enumerate() {
        let y = TEXT_TOP + (i as i32) * LINE_H;
        max_w = max_w.max(char_len(line));

        if line.is_empty() {
            out.push_str(&format!(r#"<tspan x="{ASCII_X}" y="{y}"> </tspan>"#));
        } else {
            for (j, (text, color)) in group_by_color(line, map).into_iter().enumerate() {
                let esc = escape_xml(&text);
                if j == 0 {
                    if let Some(c) = &color {
                        out.push_str(&format!(
                            r#"<tspan x="{ASCII_X}" y="{y}" fill="{c}">{esc}</tspan>"#
                        ));
                    } else {
                        out.push_str(&format!(r#"<tspan x="{ASCII_X}" y="{y}">{esc}</tspan>"#));
                    }
                } else if let Some(c) = &color {
                    out.push_str(&format!(r#"<tspan fill="{c}">{esc}</tspan>"#));
                } else {
                    out.push_str(&format!("<tspan>{esc}</tspan>"));
                }
            }
        }
        out.push('\n');
    }
    (out, max_w)
}

fn repos_value(count: u32, contributed: u32) -> String {
    format!("{count} (Contributed: {contributed})")
}

fn loc_value(add: u64, del: u64) -> String {
    format!("+{add} / -{del}")
}

fn build_lines(stats: &Stats, cfg: &Config, width: usize) -> Vec<Line> {
    let uptime = age_string(&cfg.birthday);

    vec![
        Line::Header(header(&cfg.name, width)),
        Line::Stat {
            key: "OS".into(),
            value: cfg.system.os.clone(),
        },
        Line::Stat {
            key: "Uptime".into(),
            value: uptime,
        },
        Line::Stat {
            key: "Host".into(),
            value: cfg.system.host.clone(),
        },
        Line::Stat {
            key: "Kernel".into(),
            value: cfg.system.kernel.clone(),
        },
        Line::Stat {
            key: "IDE".into(),
            value: cfg.system.ide.clone(),
        },
        Line::Blank,
        Line::Stat {
            key: "Languages.Programming".into(),
            value: cfg.languages.programming.clone(),
        },
        Line::Stat {
            key: "Languages.Computer".into(),
            value: cfg.languages.computer.clone(),
        },
        Line::Stat {
            key: "Languages.Real".into(),
            value: cfg.languages.real.clone(),
        },
        Line::Blank,
        Line::Stat {
            key: "Hobbies.Software".into(),
            value: cfg.hobbies.software.clone(),
        },
        Line::Stat {
            key: "Hobbies.Hardware".into(),
            value: cfg.hobbies.hardware.clone(),
        },
        Line::Blank,
        Line::Header(header(&cfg.headers.contact, width)),
        Line::Stat {
            key: "Email.Personal".into(),
            value: cfg.contact.personal_email.clone(),
        },
        Line::Stat {
            key: "Email.Work".into(),
            value: cfg.contact.work_email.clone(),
        },
        Line::Stat {
            key: "LinkedIn".into(),
            value: cfg.contact.linkedin.clone(),
        },
        Line::Blank,
        Line::Header(header(&cfg.headers.github_stats, width)),
        Line::Repos {
            count: stats.repos,
            contributed: stats.contributed_repos,
        },
        Line::Stat {
            key: "Stars".into(),
            value: stats.stars.to_string(),
        },
        Line::Stat {
            key: "Commits".into(),
            value: stats.commits_total.to_string(),
        },
        Line::Stat {
            key: "Followers".into(),
            value: stats.followers.to_string(),
        },
        Line::Loc {
            add: stats.loc_add,
            del: stats.loc_del,
        },
    ]
}

fn calc_width(lines: &[Line]) -> usize {
    let mut max = 0;
    for line in lines {
        let len = match line {
            Line::Stat { key, value } => 2 + char_len(key) + 2 + char_len(value),
            Line::Repos { count, contributed } => {
                2 + char_len("Repos") + 2 + char_len(&repos_value(*count, *contributed))
            }
            Line::Loc { add, del } => {
                2 + char_len("Lines changed") + 2 + char_len(&loc_value(*add, *del))
            }
            Line::Header(h) => char_len(h),
            Line::Blank => 0,
        };
        max = max.max(len);
    }
    max.max(MIN_WIDTH)
}

fn render_lines(lines: &[Line], x: f32, width: usize) -> (String, f32) {
    let mut out = String::new();
    let x = format!("{x:.1}");

    for (i, line) in lines.iter().enumerate() {
        let y = TEXT_TOP + (i as i32) * LINE_H;

        match line {
            Line::Blank => {}
            Line::Header(text) => {
                out.push_str(&format!(
                    r#"<tspan x="{x}" y="{y}">{}</tspan>"#,
                    escape_xml(text)
                ));
            }
            Line::Stat { key, value } => {
                let d = dots(key, value, width);
                out.push_str(&format!(
                    r#"<tspan x="{x}" y="{y}" class="cc">. </tspan><tspan class="key">{}: </tspan><tspan class="cc">{d}</tspan><tspan class="value">{}</tspan>"#,
                    escape_xml(key), escape_xml(value)
                ));
            }
            Line::Repos { count, contributed } => {
                let val = repos_value(*count, *contributed);
                let d = dots("Repos", &val, width);
                out.push_str(&format!(
                    r#"<tspan x="{x}" y="{y}" class="cc">. </tspan><tspan class="key">Repos: </tspan><tspan class="cc">{d}</tspan><tspan class="value">{val}</tspan>"#
                ));
            }
            Line::Loc { add, del } => {
                let val = loc_value(*add, *del);
                let d = dots("Lines changed", &val, width);
                out.push_str(&format!(
                    r#"<tspan x="{x}" y="{y}" class="cc">. </tspan><tspan class="key">Lines changed: </tspan><tspan class="cc">{d}</tspan><tspan class="addColor">+{add}</tspan><tspan class="cc"> / </tspan><tspan class="delColor">-{del}</tspan>"#
                ));
            }
        }
        if !matches!(line, Line::Blank) {
            out.push('\n');
        }
    }

    let h = lines.len() as f32 * LINE_H as f32 + TEXT_TOP as f32;
    (out, h)
}

pub fn generate_svg(stats: &Stats, config: &Config, mode: OutputMode) -> Result<String> {
    let theme = theme::get_theme(&config.theme);
    let palette = match mode {
        OutputMode::Dark => &theme.dark,
        OutputMode::Light => &theme.light,
    };

    let mut colors = palette.ascii_color_map();
    for (ch, c) in &config.ascii_colors {
        colors.insert(*ch, escape_xml(c));
    }

    let ascii = fs::read_to_string(&config.ascii_file)
        .with_context(|| format!("failed to read ASCII art file {:?}", config.ascii_file))?;
    let (ascii_svg, ascii_w) = build_ascii(&ascii, &colors);
    let ascii_h = ascii.lines().count() as f32 * LINE_H as f32 + TEXT_TOP as f32;
    let ascii_px = ascii_w as f32 * CHAR_W + ASCII_X;

    let lines = build_lines(stats, config, 0);
    let width = calc_width(&lines);
    let lines = build_lines(stats, config, width);
    let text_x = ascii_px + COL_GAP;
    let (right_svg, right_h) = render_lines(&lines, text_x, width);

    let w = (text_x + width as f32 * CHAR_W + RIGHT_PAD).round() as i32;
    let h = (ascii_h.max(right_h) + 30.0).round() as i32;

    let title = escape_xml(&config.name);

    Ok(format!(
        r#"<?xml version='1.0' encoding='UTF-8'?>
<svg xmlns="http://www.w3.org/2000/svg" width="{w}px" height="{h}px" role="img" aria-labelledby="title desc" font-family="Consolas, 'Courier New', monospace" font-size="16px">
<title id="title">{title} — GitHub stats</title>
<desc id="desc">Terminal-style GitHub profile stats card showing repositories, stars, commits, followers and line changes.</desc>
<style>
.key      {{ fill: {key}; }}
.value    {{ fill: {value}; }}
.cc       {{ fill: {cc}; }}
.addColor {{ fill: {add}; }}
.delColor {{ fill: {del}; }}
</style>
<rect width="{w}px" height="{h}px" fill="{bg}" rx="15"/>
<text fill="{text}" xml:space="preserve">
{ascii_svg}</text>
<text fill="{text}">
{right_svg}</text>
</svg>
"#,
        key = palette.key,
        value = palette.value,
        cc = palette.cc,
        add = palette.add,
        del = palette.del,
        bg = palette.bg,
        text = palette.text,
        title = title,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        Config, ContactConfig, HeadersConfig, HobbiesConfig, LanguagesConfig, SystemConfig,
    };
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn sample_stats() -> Stats {
        Stats {
            repos: 24,
            stars: 7,
            followers: 3,
            commits_total: 98,
            contributed_repos: 26,
            loc_add: 83437,
            loc_del: 106642,
        }
    }

    fn sample_config(ascii_file: &str) -> Config {
        Config {
            name: "simon@ho".into(),
            birthday: "1992-06-14".into(),
            github_username: "halfguru".into(),
            github_user_agent: "halfguru-stats".into(),
            ascii_file: ascii_file.into(),
            theme: "ayu".into(),
            ascii_colors: HashMap::new(),
            system: SystemConfig {
                os: "Test OS".into(),
                host: "Test Host".into(),
                kernel: "Test Kernel".into(),
                ide: "Test IDE".into(),
            },
            languages: LanguagesConfig {
                programming: "C++, C, Python".into(),
                computer: "JSON, YAML, LaTeX".into(),
                real: "English, French".into(),
            },
            hobbies: HobbiesConfig {
                software: "neovim".into(),
                hardware: "Raspberry Pi".into(),
            },
            contact: ContactConfig {
                personal_email: "test@example.com".into(),
                work_email: "work@example.com".into(),
                linkedin: "testlinkedin".into(),
            },
            headers: HeadersConfig {
                contact: "- Contact".into(),
                github_stats: "- GitHub Stats".into(),
            },
        }
    }

    fn ascii_file(contents: &str) -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(contents.as_bytes()).unwrap();
        file.flush().unwrap();
        file
    }

    #[test]
    fn escape_xml_escapes_markup() {
        assert_eq!(
            escape_xml("a & <b> \"c\" 'd'"),
            "a &amp; &lt;b&gt; &quot;c&quot; &apos;d&apos;"
        );
    }

    #[test]
    fn dots_align_stat_lines_to_width() {
        let key = "Nom";
        let value = "Élèveia";
        let width = 24;
        let d = dots(key, value, width);
        assert_eq!(char_len(&d), 10);
        let line = format!(". {key}: {d}{value}");
        assert_eq!(char_len(&line), width);
    }

    #[test]
    fn dots_saturate_when_content_is_wider_than_width() {
        assert_eq!(dots("A very long key", "value", 5), "");
    }

    #[test]
    fn header_fills_requested_width() {
        let h = header("simon@ho", 30);
        assert_eq!(char_len(&h), 30);
        assert!(h.starts_with("simon@ho "));
        // Should not panic when the header is wider than the target width.
        let _ = header("a very long header text", 10);
    }

    #[test]
    fn group_by_color_groups_consecutive_runs() {
        let mut map = HashMap::new();
        map.insert('a', "red".to_string());
        let groups = group_by_color("aab", &map);
        assert_eq!(
            groups,
            vec![
                ("aa".to_string(), Some("red".to_string())),
                ("b".to_string(), None),
            ]
        );
    }

    #[test]
    fn age_string_formats_years_months_days() {
        let today = jiff::civil::Date::new(2025, 6, 14).unwrap();
        assert_eq!(
            age_string_on("1992-06-14", today),
            "33 years, 0 months, 0 days"
        );
        let later = jiff::civil::Date::new(2025, 7, 16).unwrap();
        assert_eq!(
            age_string_on("1992-06-14", later),
            "33 years, 1 month, 2 days"
        );
    }

    #[test]
    fn age_string_handles_invalid_and_future_dates() {
        let today = jiff::civil::Date::new(2025, 6, 14).unwrap();
        assert_eq!(age_string_on("not-a-date", today), "Unknown");
        assert_eq!(age_string_on("2024-02-30", today), "Unknown");
        assert_eq!(age_string_on("2030-01-01", today), "Unknown");
    }

    #[test]
    fn generate_svg_uses_distinct_dark_and_light_palettes() {
        let ascii = ascii_file("OOl .\n");
        let cfg = sample_config(ascii.path().to_str().unwrap());
        let stats = sample_stats();

        let dark = generate_svg(&stats, &cfg, OutputMode::Dark).unwrap();
        let light = generate_svg(&stats, &cfg, OutputMode::Light).unwrap();

        let theme = theme::get_theme(&cfg.theme);
        assert!(dark.contains(&format!("fill=\"{}\"", theme.dark.bg)));
        assert!(dark.contains(&format!("fill: {};", theme.dark.key)));
        assert!(!dark.contains(&format!("fill=\"{}\"", theme.light.bg)));

        assert!(light.contains(&format!("fill=\"{}\"", theme.light.bg)));
        assert!(light.contains(&format!("fill: {};", theme.light.key)));
        assert!(light.contains(&format!("fill: {};", theme.light.add)));
        assert!(!light.contains(&format!("fill=\"{}\"", theme.dark.bg)));
    }

    #[test]
    fn generate_svg_escapes_config_text() {
        let ascii = ascii_file("OO\n");
        let mut cfg = sample_config(ascii.path().to_str().unwrap());
        cfg.name = "a<b&c".into();
        let svg = generate_svg(&sample_stats(), &cfg, OutputMode::Dark).unwrap();
        assert!(svg.contains("a&lt;b&amp;c"));
        assert!(!svg.contains(">a<b&c"));
    }

    #[test]
    fn generate_svg_reports_line_changes_without_net_total() {
        let ascii = ascii_file("OO\n");
        let cfg = sample_config(ascii.path().to_str().unwrap());
        let svg = generate_svg(&sample_stats(), &cfg, OutputMode::Dark).unwrap();
        assert!(svg.contains("Lines changed"));
        assert!(svg.contains("+83437"));
        assert!(svg.contains("-106642"));
        assert!(!svg.contains("LoC on GitHub"));
    }

    #[test]
    fn generate_svg_is_accessible_and_escapes_title() {
        let ascii = ascii_file("OO\n");
        let mut cfg = sample_config(ascii.path().to_str().unwrap());
        cfg.name = "a<b&c".into();
        let svg = generate_svg(&sample_stats(), &cfg, OutputMode::Dark).unwrap();
        assert!(svg.contains(r#"role="img""#));
        assert!(svg.contains(r#"aria-labelledby="title desc""#));
        assert!(svg.contains(r#"<title id="title">a&lt;b&amp;c — GitHub stats</title>"#));
        assert!(svg.contains(r#"<desc id="desc">"#));
        assert!(svg.contains("Consolas, 'Courier New', monospace"));
        assert!(!svg.contains("ConsolasFallback"));
    }

    #[test]
    fn generate_svg_errors_on_missing_ascii_file() {
        let cfg = sample_config("definitely/not/a/real/ascii.txt");
        let err = generate_svg(&sample_stats(), &cfg, OutputMode::Dark).unwrap_err();
        assert!(
            format!("{err:#}").contains("failed to read ASCII art file"),
            "{err:#}"
        );
    }
}
