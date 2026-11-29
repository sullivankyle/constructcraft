//! Keyboard shortcuts typed in the views: one to three letters or digits
//! (`L`, `DI`, `WAF`), optionally after one modifier (`Ctrl+Q`, `Alt+WA`),
//! read from and written as that text, and what a typed sequence runs.
//!
//! The functions here work on any list of bindings, so the matching rules
//! are tested without a window: `app::shortcuts` feeds them the keys typed
//! and `commands::bindings` the shortcuts of the commands.

/// The most letters or digits in one shortcut.
pub const MAX_KEYS: usize = 3;

/// Letters that Ctrl keeps for the standard commands (save, undo, redo,
/// the clipboard, open, new, the palette, close, select all): a custom
/// Ctrl shortcut may not start with them.
pub const RESERVED_CTRL: [char; 11] = ['S', 'Z', 'Y', 'C', 'V', 'X', 'O', 'N', 'P', 'W', 'A'];

/// The one modifier a shortcut may have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Modifier {
    /// Ctrl (Cmd on macOS).
    Ctrl,
    Shift,
    Alt,
}

impl Modifier {
    /// Its name in a shortcut's text (`Ctrl+Q`).
    pub fn name(self) -> &'static str {
        match self {
            Modifier::Ctrl => "Ctrl",
            Modifier::Shift => "Shift",
            Modifier::Alt => "Alt",
        }
    }

    fn parse(text: &str) -> Option<Modifier> {
        match text.trim().to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "strg" => Some(Modifier::Ctrl),
            "shift" => Some(Modifier::Shift),
            "alt" | "option" => Some(Modifier::Alt),
            _ => None,
        }
    }

    /// The modifier held in `m` when it is exactly one of them.
    pub fn held(m: egui::Modifiers) -> Option<Modifier> {
        match (m.command || m.ctrl || m.mac_cmd, m.shift, m.alt) {
            (true, false, false) => Some(Modifier::Ctrl),
            (false, true, false) => Some(Modifier::Shift),
            (false, false, true) => Some(Modifier::Alt),
            _ => None,
        }
    }
}

/// A shortcut: up to [`MAX_KEYS`] capital letters or digits, after at most
/// one modifier. Without a modifier it starts with a letter (digits typed
/// in a view are lengths).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub modifier: Option<Modifier>,
    pub keys: String,
}

impl Shortcut {
    /// Read `WA`, `waf`, `Ctrl+Q` or `alt + wa`; `None` for anything else
    /// (`Space`, `Ctrl+Shift+S`, four letters, `1A`).
    pub fn parse(text: &str) -> Option<Shortcut> {
        let text = text.trim();
        let (modifier, keys) = match text.split_once('+') {
            Some((m, k)) => (Some(Modifier::parse(m)?), k.trim()),
            None => (None, text),
        };
        let keys = keys.to_ascii_uppercase();
        let valid = (1..=MAX_KEYS).contains(&keys.len())
            && keys.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            && (modifier.is_some() || keys.starts_with(|c: char| c.is_ascii_uppercase()));
        valid.then_some(Shortcut { modifier, keys })
    }

    /// The shortcut as it is shown and stored: `WA`, `Ctrl+Q`.
    pub fn text(&self) -> String {
        match self.modifier {
            Some(m) => format!("{}+{}", m.name(), self.keys),
            None => self.keys.clone(),
        }
    }

    /// Ctrl with a letter the standard commands keep (see [`RESERVED_CTRL`]).
    pub fn reserved(&self) -> bool {
        self.modifier == Some(Modifier::Ctrl) && self.keys.chars().next().is_some_and(|c| RESERVED_CTRL.contains(&c))
    }
}

/// The letter or digit of a key (`None` for the other keys).
pub fn key_char(key: egui::Key) -> Option<char> {
    use egui::Key::*;
    Some(match key {
        A => 'A',
        B => 'B',
        C => 'C',
        D => 'D',
        E => 'E',
        F => 'F',
        G => 'G',
        H => 'H',
        I => 'I',
        J => 'J',
        K => 'K',
        L => 'L',
        M => 'M',
        N => 'N',
        O => 'O',
        P => 'P',
        Q => 'Q',
        R => 'R',
        S => 'S',
        T => 'T',
        U => 'U',
        V => 'V',
        W => 'W',
        X => 'X',
        Y => 'Y',
        Z => 'Z',
        Num0 => '0',
        Num1 => '1',
        Num2 => '2',
        Num3 => '3',
        Num4 => '4',
        Num5 => '5',
        Num6 => '6',
        Num7 => '7',
        Num8 => '8',
        Num9 => '9',
        _ => return None,
    })
}

/// The keys typed toward a shortcut in a view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct KeyBuffer {
    /// The modifier held while they were typed.
    pub modifier: Option<Modifier>,
    /// The last [`MAX_KEYS`] letters or digits, in capitals.
    pub keys: String,
    /// They are the last thing typed (no click, typed length or other key
    /// since): only then do Enter and Space run them, so a stray letter
    /// never takes the Enter a tool waits for.
    pub fresh: bool,
    /// When the last key was typed (egui input time, in seconds).
    pub at: f64,
}

impl KeyBuffer {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Add `key`, typed with `modifier` held at time `at`: another modifier
    /// starts over, and past [`MAX_KEYS`] the oldest key drops.
    pub fn push(&mut self, modifier: Option<Modifier>, key: char, at: f64) {
        if modifier != self.modifier {
            self.keys.clear();
            self.modifier = modifier;
        }
        self.keys.push(key.to_ascii_uppercase());
        while self.keys.len() > MAX_KEYS {
            self.keys.remove(0);
        }
        self.fresh = true;
        self.at = at;
    }

    /// What was typed, as a shortcut's text (`WA`, `Ctrl+Q`).
    pub fn text(&self) -> String {
        Shortcut { modifier: self.modifier, keys: self.keys.clone() }.text()
    }
}

/// What the shortcut `keys` (with `modifier`) runs.
pub fn exact<'a, T>(bindings: &'a [(Shortcut, T)], modifier: Option<Modifier>, keys: &str) -> Option<&'a T> {
    bindings.iter().find(|(s, _)| s.modifier == modifier && s.keys == keys).map(|(_, t)| t)
}

/// Whether a longer shortcut starts with `keys`.
fn longer<T>(bindings: &[(Shortcut, T)], modifier: Option<Modifier>, keys: &str) -> bool {
    bindings.iter().any(|(s, _)| s.modifier == modifier && s.keys.len() > keys.len() && s.keys.starts_with(keys))
}

/// The last `n` keys of `keys` (`None` when there are fewer).
fn last(keys: &str, n: usize) -> Option<&str> {
    keys.len().checked_sub(n).and_then(|start| keys.get(start..))
}

/// What runs at once, as soon as the last key of `buffer` is typed:
/// - with a modifier, a shortcut that no longer one starts with;
/// - without one, when `immediate` is on (two-letter shortcuts run at
///   once, as they always did), the two-letter shortcut the last two keys
///   make, unless a longer shortcut starts with them or with all the keys
///   typed; everything else waits for Enter or Space ([`confirm`]).
pub fn on_key<'a, T>(bindings: &'a [(Shortcut, T)], buffer: &KeyBuffer, immediate: bool) -> Option<&'a T> {
    let keys = buffer.keys.as_str();
    if buffer.modifier.is_some() {
        return exact(bindings, buffer.modifier, keys).filter(|_| !longer(bindings, buffer.modifier, keys));
    }
    if !immediate {
        return None;
    }
    // A three-key shortcut is being typed.
    if keys.len() > 2 && (exact(bindings, None, keys).is_some() || longer(bindings, None, keys)) {
        return None;
    }
    let two = last(keys, 2)?;
    exact(bindings, None, two).filter(|_| !longer(bindings, None, two))
}

/// What Enter or Space runs: the longest run of the last keys typed that is
/// a shortcut (so a stray letter before them does not matter); nothing
/// unless the keys are [`KeyBuffer::fresh`].
pub fn confirm<'a, T>(bindings: &'a [(Shortcut, T)], buffer: &KeyBuffer) -> Option<&'a T> {
    if !buffer.fresh {
        return None;
    }
    (1..=buffer.keys.len()).rev().find_map(|n| exact(bindings, buffer.modifier, last(&buffer.keys, n)?))
}

/// The shortcuts that start with the longest run of the last keys typed
/// that any shortcut starts with: what the status bar offers.
pub fn candidates<'a, T>(bindings: &'a [(Shortcut, T)], buffer: &KeyBuffer) -> Vec<&'a (Shortcut, T)> {
    if !buffer.fresh {
        return Vec::new();
    }
    for n in (1..=buffer.keys.len()).rev() {
        let Some(typed) = last(&buffer.keys, n) else { continue };
        let found: Vec<&(Shortcut, T)> =
            bindings.iter().filter(|(s, _)| s.modifier == buffer.modifier && s.keys.starts_with(typed)).collect();
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Shortcut {
        Shortcut::parse(text).unwrap()
    }

    /// Type `keys` (plain) into a fresh buffer, returning what ran at once.
    fn typed<'a>(
        bindings: &'a [(Shortcut, &'static str)],
        keys: &str,
        immediate: bool,
    ) -> (KeyBuffer, Option<&'a &'static str>) {
        let mut buffer = KeyBuffer::default();
        for ch in keys.chars() {
            buffer.push(None, ch, 0.0);
            if let Some(ran) = on_key(bindings, &buffer, immediate) {
                return (KeyBuffer::default(), Some(ran));
            }
        }
        (buffer, None)
    }

    #[test]
    fn shortcuts_read_and_write_their_text() {
        for (text, shown) in [
            ("WA", "WA"),
            ("waf", "WAF"),
            (" l ", "L"),
            ("Ctrl+Q", "Ctrl+Q"),
            ("control + q1", "Ctrl+Q1"),
            ("ALT+wa", "Alt+WA"),
            ("Shift+D", "Shift+D"),
            ("Ctrl+1", "Ctrl+1"),
            ("D2", "D2"),
        ] {
            let shortcut = key(text);
            assert_eq!(shortcut.text(), shown, "{text}");
            assert_eq!(Shortcut::parse(&shortcut.text()), Some(shortcut), "round trip of {text}");
        }
        for bad in ["", "WAFX", "1A", "Space", "Delete", "Ctrl+", "Ctrl+Shift+S", "Super+A", "W-A", "Ç"] {
            assert_eq!(Shortcut::parse(bad), None, "{bad}");
        }
        // The old two-letter keys are still shortcuts, unchanged.
        assert_eq!(key("MV"), Shortcut { modifier: None, keys: "MV".into() });
    }

    #[test]
    fn standard_ctrl_letters_are_reserved() {
        for letter in ["S", "Z", "Y", "C", "V", "X", "O", "N", "P", "SA"] {
            let reserved = format!("Ctrl+{letter}");
            assert!(key(&reserved).reserved(), "{reserved}");
        }
        for free in ["Ctrl+Q", "Ctrl+1", "Alt+S", "Shift+Z", "S", "SA"] {
            assert!(!key(free).reserved(), "{free}");
        }
    }

    /// `W`, `WA` and `WAF` all exist: nothing runs before Enter or Space,
    /// which run exactly what was typed.
    #[test]
    fn longer_shortcuts_wait_for_enter() {
        let bindings = [(key("W"), "w"), (key("WA"), "wall"), (key("WAF"), "framing"), (key("DI"), "dim")];
        for immediate in [false, true] {
            for (keys, want) in [("W", "w"), ("WA", "wall"), ("WAF", "framing")] {
                let (buffer, ran) = typed(&bindings, keys, immediate);
                assert_eq!(ran, None, "{keys} waits (immediate: {immediate})");
                assert_eq!(confirm(&bindings, &buffer), Some(&want), "{keys} + Enter");
            }
        }
        // A two-letter shortcut no longer one starts with runs at once only when immediate.
        assert_eq!(typed(&bindings, "DI", true).1, Some(&"dim"));
        let (buffer, ran) = typed(&bindings, "DI", false);
        assert_eq!(ran, None);
        assert_eq!(confirm(&bindings, &buffer), Some(&"dim"));
        // A stray letter before the keys does not matter.
        let (buffer, _) = typed(&bindings, "QWAF", false);
        assert_eq!(buffer.keys, "WAF", "at most three keys are kept");
        assert_eq!(confirm(&bindings, &buffer), Some(&"framing"));
        let (buffer, _) = typed(&bindings, "QW", false);
        assert_eq!(confirm(&bindings, &buffer), Some(&"w"));
        // Keys that are no shortcut run nothing, and stale keys never run.
        let (mut buffer, _) = typed(&bindings, "QQ", false);
        assert_eq!(confirm(&bindings, &buffer), None);
        buffer = typed(&bindings, "WA", false).0;
        buffer.fresh = false;
        assert_eq!(confirm(&bindings, &buffer), None, "a click since");
        // The status bar offers what the keys start.
        let (buffer, _) = typed(&bindings, "WA", false);
        let offered: Vec<&str> = candidates(&bindings, &buffer).iter().map(|(_, t)| *t).collect();
        assert_eq!(offered, ["wall", "framing"]);
    }

    /// With only two-letter shortcuts (the defaults) and `immediate` on, the
    /// last two letters typed run at once, as they always did.
    #[test]
    fn two_letter_keys_run_at_once_as_before() {
        let bindings = [(key("WA"), "wall"), (key("AL"), "align"), (key("MV"), "move")];
        assert_eq!(typed(&bindings, "WA", true).1, Some(&"wall"));
        assert_eq!(typed(&bindings, "XWA", true).1, Some(&"wall"), "after a stray letter");
        assert_eq!(typed(&bindings, "QZMV", true).1, Some(&"move"));
        assert_eq!(typed(&bindings, "QZ", true).1, None);
        // A three-letter shortcut being typed wins over the two-letter one its last keys make.
        let bindings = [(key("WAL"), "wall layers"), (key("AL"), "align")];
        let (buffer, ran) = typed(&bindings, "WAL", true);
        assert_eq!(ran, None);
        assert_eq!(confirm(&bindings, &buffer), Some(&"wall layers"));
    }

    #[test]
    fn modifier_shortcuts_run_when_complete() {
        let bindings = [(key("Ctrl+Q"), "q"), (key("Alt+W"), "w"), (key("Alt+WA"), "wa"), (key("Q"), "plain")];
        let mut buffer = KeyBuffer::default();
        buffer.push(Some(Modifier::Ctrl), 'q', 0.0);
        assert_eq!(on_key(&bindings, &buffer, false), Some(&"q"), "Ctrl+Q runs at once");
        buffer.clear();
        buffer.push(Some(Modifier::Alt), 'W', 0.0);
        assert_eq!(on_key(&bindings, &buffer, true), None, "Alt+WA starts with it");
        assert_eq!(confirm(&bindings, &buffer), Some(&"w"));
        buffer.push(Some(Modifier::Alt), 'A', 0.0);
        assert_eq!(on_key(&bindings, &buffer, true), Some(&"wa"));
        // Another modifier starts over.
        buffer.push(None, 'Q', 0.0);
        assert_eq!((buffer.modifier, buffer.keys.as_str()), (None, "Q"));
        assert_eq!(buffer.text(), "Q");
        assert_eq!(confirm(&bindings, &buffer), Some(&"plain"));
    }

    #[test]
    fn letter_and_digit_keys_have_their_char() {
        assert_eq!(key_char(egui::Key::W), Some('W'));
        assert_eq!(key_char(egui::Key::Num7), Some('7'));
        assert_eq!(key_char(egui::Key::Enter), None);
        assert_eq!(Modifier::held(egui::Modifiers::COMMAND), Some(Modifier::Ctrl));
        assert_eq!(Modifier::held(egui::Modifiers::ALT), Some(Modifier::Alt));
        assert_eq!(Modifier::held(egui::Modifiers::SHIFT), Some(Modifier::Shift));
        assert_eq!(Modifier::held(egui::Modifiers::NONE), None);
        assert_eq!(Modifier::held(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT), None);
    }
}
