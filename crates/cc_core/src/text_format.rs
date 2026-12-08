//! How a text type writes its notes beyond their size: bold, italic,
//! underlined, narrower or wider letters, line spacing and tab stops.

use serde::{Deserialize, Serialize};

/// Narrowest and widest letters (`width_factor`).
pub const WIDTH_FACTOR: std::ops::RangeInclusive<f64> = 0.2..=5.0;
/// Tightest and loosest line spacing (`line_spacing`, times the normal).
pub const LINE_SPACING: std::ops::RangeInclusive<f64> = 0.5..=5.0;
/// Most tab stops a type keeps.
pub const MAX_TAB_STOPS: usize = 32;
/// Farthest tab stop, paper millimeters.
pub const MAX_TAB_STOP: f64 = 2000.0;

/// The format of a text type's notes. The default writes them as before:
/// regular, normal width and spacing, tabs every four text heights.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextFormat {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub underline: bool,
    /// Letters' width, times the font's (0.8 condenses them).
    pub width_factor: f64,
    /// Distance between lines, times the normal (1.6 text heights).
    pub line_spacing: f64,
    /// Where a tab moves the text to, paper millimeters from the note's
    /// left side, increasing; past the last, every four text heights.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tab_stops: Vec<f64>,
}

impl Default for TextFormat {
    fn default() -> Self {
        TextFormat {
            bold: false,
            italic: false,
            underline: false,
            width_factor: 1.0,
            line_spacing: 1.0,
            tab_stops: Vec::new(),
        }
    }
}

impl TextFormat {
    pub fn is_default(&self) -> bool {
        *self == TextFormat::default()
    }

    /// What is wrong with the format, if anything (for commands, which
    /// refuse it rather than repair it).
    pub fn problem(&self) -> Option<String> {
        if !(self.width_factor.is_finite() && WIDTH_FACTOR.contains(&self.width_factor)) {
            return Some(format!("width_factor must be from {} to {}", WIDTH_FACTOR.start(), WIDTH_FACTOR.end()));
        }
        if !(self.line_spacing.is_finite() && LINE_SPACING.contains(&self.line_spacing)) {
            return Some(format!("line_spacing must be from {} to {}", LINE_SPACING.start(), LINE_SPACING.end()));
        }
        if self.tab_stops.len() > MAX_TAB_STOPS {
            return Some(format!("at most {MAX_TAB_STOPS} tab stops"));
        }
        let mut last = 0.0;
        for &stop in &self.tab_stops {
            if !(stop.is_finite() && stop > last && stop <= MAX_TAB_STOP) {
                return Some(format!("tab stops must increase, from above 0 to {MAX_TAB_STOP} mm"));
            }
            last = stop;
        }
        None
    }

    /// Put the format right after loading a file; returns the repairs made.
    pub fn repair(&mut self) -> usize {
        let mut repairs = 0;
        if !(self.width_factor.is_finite() && WIDTH_FACTOR.contains(&self.width_factor)) {
            self.width_factor = 1.0;
            repairs += 1;
        }
        if !(self.line_spacing.is_finite() && LINE_SPACING.contains(&self.line_spacing)) {
            self.line_spacing = 1.0;
            repairs += 1;
        }
        let before = self.tab_stops.len();
        let mut last = 0.0;
        self.tab_stops.retain(|&stop| {
            let keep = stop.is_finite() && stop > last && stop <= MAX_TAB_STOP;
            if keep {
                last = stop;
            }
            keep
        });
        self.tab_stops.truncate(MAX_TAB_STOPS);
        repairs + usize::from(self.tab_stops.len() != before)
    }

    /// The stop a tab at `x` (paper millimeters from the left side) moves to,
    /// for text `size` high: the first stop past `x`.
    pub fn next_stop(&self, x: f64, size: f64) -> f64 {
        if let Some(stop) = self.tab_stops.iter().copied().find(|&s| s > x + 1e-9) {
            return stop;
        }
        let every = (size * 4.0).max(0.1);
        let from = self.tab_stops.last().copied().unwrap_or(0.0);
        from + ((x - from) / every + 1e-9).floor().max(-1.0) * every + every
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_go_to_the_next_stop_then_every_four_heights() {
        let f = TextFormat { tab_stops: vec![6.0, 20.0], ..TextFormat::default() };
        assert_eq!(f.next_stop(0.0, 2.5), 6.0);
        assert_eq!(f.next_stop(5.9, 2.5), 6.0);
        assert_eq!(f.next_stop(6.0, 2.5), 20.0);
        assert_eq!(f.next_stop(20.0, 2.5), 30.0);
        assert_eq!(f.next_stop(31.0, 2.5), 40.0);
        let plain = TextFormat::default();
        assert_eq!(plain.next_stop(0.0, 2.5), 10.0);
        assert_eq!(plain.next_stop(12.0, 2.5), 20.0);
    }

    #[test]
    fn bad_values_are_refused_or_repaired() {
        assert!(TextFormat::default().problem().is_none());
        let bad = TextFormat {
            width_factor: 0.0,
            line_spacing: f64::NAN,
            tab_stops: vec![5.0, 3.0, f64::INFINITY, 9.0],
            ..TextFormat::default()
        };
        assert!(bad.problem().is_some());
        let mut fixed = bad;
        assert_eq!(fixed.repair(), 3);
        assert_eq!(fixed.width_factor, 1.0);
        assert_eq!(fixed.line_spacing, 1.0);
        assert_eq!(fixed.tab_stops, vec![5.0, 9.0]);
        assert!(fixed.problem().is_none());
    }
}
