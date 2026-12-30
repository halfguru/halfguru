//! Color themes for SVG output.
//!
//! Each theme provides a dark and a light [`ThemePalette`]. ASCII art characters
//! are grouped by density (high/medium/low) for coloring.

use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemePalette {
    pub bg: &'static str,
    pub text: &'static str,
    pub key: &'static str,
    pub value: &'static str,
    pub cc: &'static str,
    pub add: &'static str,
    pub del: &'static str,
    pub ascii_high: &'static str,
    pub ascii_medium: &'static str,
    pub ascii_low: &'static str,
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub dark: ThemePalette,
    pub light: ThemePalette,
}

impl ThemePalette {
    /// Maps ASCII art characters to theme colors.
    ///
    /// Character groups (for jp2a-generated art):
    /// - High density: K, X, N, W, 0, O (dark areas)
    /// - Medium: c, o, x, d, k
    /// - Low density: . , ' : ; (light areas)
    pub fn ascii_color_map(&self) -> HashMap<char, String> {
        let mut map = HashMap::new();
        let high = self.ascii_high.to_string();
        let medium = self.ascii_medium.to_string();
        let low = self.ascii_low.to_string();

        for ch in ['K', 'X', 'N', 'W', '0', 'O'] {
            map.insert(ch, high.clone());
        }
        for ch in ['c', 'o', 'x', 'd', 'k'] {
            map.insert(ch, medium.clone());
        }
        for ch in ['.', ',', '\'', ':', ';'] {
            map.insert(ch, low.clone());
        }
        map
    }
}

const THEME_NAMES: &[&str] = &[
    "github",
    "matrix",
    "gruvbox",
    "nord",
    "dracula",
    "monokai",
    "catppuccin",
    "synthwave",
    "ayu",
];

pub fn theme_names() -> &'static [&'static str] {
    THEME_NAMES
}

pub fn is_valid_theme(name: &str) -> bool {
    THEME_NAMES.contains(&name)
}

/// Looks up a theme by name. Unknown names fall back to `github`; use
/// [`is_valid_theme`] to validate user input before calling this.
pub fn get_theme(name: &str) -> &'static Theme {
    match name {
        "matrix" => &MATRIX,
        "gruvbox" => &GRUVBOX,
        "nord" => &NORD,
        "dracula" => &DRACULA,
        "monokai" => &MONOKAI,
        "catppuccin" => &CATPPUCCIN,
        "synthwave" => &SYNTHWAVE,
        "ayu" => &AYU,
        "github" => &GITHUB,
        _ => &GITHUB,
    }
}

const GITHUB: Theme = Theme {
    dark: ThemePalette {
        bg: "#0d1117",
        text: "#c9d1d9",
        key: "#ffa657",
        value: "#a5d6ff",
        cc: "#6e7681",
        add: "#3fb950",
        del: "#f85149",
        ascii_high: "#58a6ff",
        ascii_medium: "#8b949e",
        ascii_low: "#30363d",
    },
    light: ThemePalette {
        bg: "#ffffff",
        text: "#24292f",
        key: "#953800",
        value: "#0550ae",
        cc: "#6e7781",
        add: "#1a7f37",
        del: "#cf222e",
        ascii_high: "#0969da",
        ascii_medium: "#57606a",
        ascii_low: "#afb8c1",
    },
};

const MATRIX: Theme = Theme {
    dark: ThemePalette {
        bg: "#0d0d0d",
        text: "#00ff41",
        key: "#39ff14",
        value: "#00cc33",
        cc: "#008f11",
        add: "#00ff41",
        del: "#ff3131",
        ascii_high: "#00ff41",
        ascii_medium: "#00cc33",
        ascii_low: "#008f11",
    },
    light: ThemePalette {
        bg: "#f4fff6",
        text: "#0b3d0b",
        key: "#087f23",
        value: "#0a6b26",
        cc: "#4b7f52",
        add: "#087f23",
        del: "#b3261e",
        ascii_high: "#087f23",
        ascii_medium: "#2e8b3a",
        ascii_low: "#7fbf87",
    },
};

const GRUVBOX: Theme = Theme {
    dark: ThemePalette {
        bg: "#282828",
        text: "#ebdbb2",
        key: "#fb4934",
        value: "#8ec07c",
        cc: "#928374",
        add: "#b8bb26",
        del: "#fb4934",
        ascii_high: "#fb4934",
        ascii_medium: "#8ec07c",
        ascii_low: "#fabd2f",
    },
    light: ThemePalette {
        bg: "#fbf1c7",
        text: "#3c3836",
        key: "#9d0006",
        value: "#427b58",
        cc: "#928374",
        add: "#427b58",
        del: "#9d0006",
        ascii_high: "#9d0006",
        ascii_medium: "#427b58",
        ascii_low: "#b57614",
    },
};

const NORD: Theme = Theme {
    dark: ThemePalette {
        bg: "#2e3440",
        text: "#eceff4",
        key: "#88c0d0",
        value: "#81a1c1",
        cc: "#4c566a",
        add: "#a3be8c",
        del: "#bf616a",
        ascii_high: "#88c0d0",
        ascii_medium: "#81a1c1",
        ascii_low: "#5e81ac",
    },
    light: ThemePalette {
        bg: "#eceff4",
        text: "#2e3440",
        key: "#5e81ac",
        value: "#3b6e8f",
        cc: "#7b88a1",
        add: "#2f7d5a",
        del: "#bf4e5a",
        ascii_high: "#5e81ac",
        ascii_medium: "#4c6a92",
        ascii_low: "#8f9bb3",
    },
};

const DRACULA: Theme = Theme {
    dark: ThemePalette {
        bg: "#282a36",
        text: "#f8f8f2",
        key: "#bd93f9",
        value: "#ff79c6",
        cc: "#6272a4",
        add: "#50fa7b",
        del: "#ff5555",
        ascii_high: "#bd93f9",
        ascii_medium: "#ff79c6",
        ascii_low: "#f1fa8c",
    },
    light: ThemePalette {
        bg: "#f8f8f2",
        text: "#282a36",
        key: "#7d3ac1",
        value: "#b5306f",
        cc: "#6272a4",
        add: "#2f7d5a",
        del: "#c2364a",
        ascii_high: "#7d3ac1",
        ascii_medium: "#b5306f",
        ascii_low: "#8a7a1f",
    },
};

const MONOKAI: Theme = Theme {
    dark: ThemePalette {
        bg: "#272822",
        text: "#f8f8f2",
        key: "#f92672",
        value: "#66d9ef",
        cc: "#75715e",
        add: "#a6e22e",
        del: "#f92672",
        ascii_high: "#f92672",
        ascii_medium: "#66d9ef",
        ascii_low: "#e6db74",
    },
    light: ThemePalette {
        bg: "#fafaf5",
        text: "#272822",
        key: "#c2185b",
        value: "#0b7285",
        cc: "#75715e",
        add: "#2f7d5a",
        del: "#c2364a",
        ascii_high: "#c2185b",
        ascii_medium: "#0b7285",
        ascii_low: "#8a7a1f",
    },
};

const CATPPUCCIN: Theme = Theme {
    dark: ThemePalette {
        bg: "#1e1e2e",
        text: "#cdd6f4",
        key: "#f38ba8",
        value: "#a6e3a1",
        cc: "#6c7086",
        add: "#a6e3a1",
        del: "#f38ba8",
        ascii_high: "#f38ba8",
        ascii_medium: "#a6e3a1",
        ascii_low: "#f9e2af",
    },
    light: ThemePalette {
        bg: "#eff1f5",
        text: "#4c4f69",
        key: "#d20f39",
        value: "#40a02b",
        cc: "#8c8fa1",
        add: "#40a02b",
        del: "#d20f39",
        ascii_high: "#d20f39",
        ascii_medium: "#40a02b",
        ascii_low: "#df8e1d",
    },
};

const SYNTHWAVE: Theme = Theme {
    dark: ThemePalette {
        bg: "#1a1a2e",
        text: "#eaeaea",
        key: "#fe4a49",
        value: "#2ab7ca",
        cc: "#4a4a6a",
        add: "#2ab7ca",
        del: "#fe4a49",
        ascii_high: "#fe4a49",
        ascii_medium: "#2ab7ca",
        ascii_low: "#fed766",
    },
    light: ThemePalette {
        bg: "#fff5f7",
        text: "#1a1a2e",
        key: "#c9184a",
        value: "#0a6e8a",
        cc: "#6a5a8a",
        add: "#1a7f37",
        del: "#c9184a",
        ascii_high: "#c9184a",
        ascii_medium: "#0a6e8a",
        ascii_low: "#a15c00",
    },
};

const AYU: Theme = Theme {
    dark: ThemePalette {
        bg: "#0f1419",
        text: "#e6e1cf",
        key: "#ff8f40",
        value: "#e6b450",
        cc: "#5c6773",
        add: "#aad94c",
        del: "#f07178",
        ascii_high: "#ff8f40",
        ascii_medium: "#e6b450",
        ascii_low: "#b8cc52",
    },
    light: ThemePalette {
        bg: "#fcfcfc",
        text: "#1f2430",
        key: "#b35c00",
        value: "#7a5d00",
        cc: "#5c6773",
        add: "#2f7d5a",
        del: "#cf222e",
        ascii_high: "#b35c00",
        ascii_medium: "#7a5d00",
        ascii_low: "#5b7a1f",
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    fn relative_luminance(hex: &str) -> f64 {
        let hex = hex.trim_start_matches('#');
        assert_eq!(hex.len(), 6, "expected 6-digit hex color, got {hex:?}");
        let channel = |i: usize| -> f64 {
            let v = u8::from_str_radix(&hex[i..i + 2], 16).unwrap() as f64 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(0) + 0.7152 * channel(2) + 0.0722 * channel(4)
    }

    #[test]
    fn all_themes_have_dark_and_light_variants() {
        for name in theme_names() {
            assert!(is_valid_theme(name), "{name} should be valid");
            let theme = get_theme(name);
            assert_ne!(theme.dark, theme.light, "{name} light palette matches dark");
            assert!(
                relative_luminance(theme.dark.bg) < 0.2,
                "{name} dark bg is not dark"
            );
            assert!(
                relative_luminance(theme.light.bg) > 0.7,
                "{name} light bg is not light"
            );
        }
    }

    #[test]
    fn unknown_theme_falls_back_and_is_invalid() {
        assert!(!is_valid_theme("does-not-exist"));
        assert_eq!(get_theme("does-not-exist").dark, get_theme("github").dark);
    }

    #[test]
    fn ascii_color_map_covers_density_groups() {
        let palette = &get_theme("github").dark;
        let map = palette.ascii_color_map();
        assert_eq!(map.get(&'K'), Some(&palette.ascii_high.to_string()));
        assert_eq!(map.get(&'c'), Some(&palette.ascii_medium.to_string()));
        assert_eq!(map.get(&'.'), Some(&palette.ascii_low.to_string()));
        assert!(!map.contains_key(&' '));
    }
}
