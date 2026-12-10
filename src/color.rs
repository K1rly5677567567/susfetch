//! Tiny ANSI styling helper. Colors are only used when stdout is a terminal,
//! `NO_COLOR` is not set and `--no-color` was not passed.

use std::io::IsTerminal;

pub struct Style {
    enabled: bool,
}

impl Style {
    pub fn new(no_color: bool) -> Self {
        let enabled =
            !no_color && std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal();
        Self { enabled }
    }

    pub fn label(&self, text: &str) -> String {
        self.wrap("1;35", text)
    }

    pub fn bold(&self, text: &str) -> String {
        self.wrap("1", text)
    }

    /// Color a line along a pink -> violet gradient (`t` in `0.0..=1.0`).
    pub fn gradient(&self, text: &str, t: f64) -> String {
        if !self.enabled {
            return text.to_string();
        }

        let t = t.clamp(0.0, 1.0);
        let mix = |from: u8, to: u8| (from as f64 + (to as f64 - from as f64) * t).round() as u8;
        let (r, g, b) = (mix(255, 122), mix(79, 92), mix(163, 255));

        format!("\x1b[38;2;{r};{g};{b}m{text}\x1b[0m")
    }

    fn wrap(&self, code: &str, text: &str) -> String {
        if self.enabled {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
}
