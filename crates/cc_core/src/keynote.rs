//! Keynotes: a table of short keys and their text, read from a keynote file,
//! that types point to by their `keynote` key (see
//! [`crate::ElementTypeInfo::keynote`]). Tags and schedules show a type's key
//! with `{Keynote}` and its text with `{KeynoteText}`, and a keynote legend
//! lists the keynotes the model uses.
//!
//! A keynote file is plain text, one keynote per line: the key, a tab, the
//! text and, optionally, a tab and the key of its parent (a heading that
//! groups it). Blank lines and lines starting with `#` are skipped.

use serde::{Deserialize, Serialize};

/// Most keynotes a project keeps.
pub const MAX_KEYNOTES: usize = 10_000;
/// Longest key, characters.
pub const MAX_KEYNOTE_KEY: usize = 64;
/// Longest keynote text, characters.
pub const MAX_KEYNOTE_TEXT: usize = 1000;

/// One keynote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keynote {
    pub key: String,
    pub text: String,
    /// The key of the keynote that groups this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

/// A key cleaned up: trimmed, without control characters, at most
/// [`MAX_KEYNOTE_KEY`] characters; `None` when nothing is left.
pub fn clean_key(key: &str) -> Option<String> {
    let k: String = key.trim().chars().filter(|c| !c.is_control()).take(MAX_KEYNOTE_KEY).collect();
    let k = k.trim().to_string();
    (!k.is_empty()).then_some(k)
}

fn clean_text(text: &str) -> String {
    let t: String = text.trim().chars().filter(|c| !c.is_control()).take(MAX_KEYNOTE_TEXT).collect();
    t.trim().to_string()
}

/// Reads a keynote file. A line without a key is skipped; a key seen again
/// replaces the earlier keynote. Errors name the first line that has a key
/// but no tab, or a file with more than [`MAX_KEYNOTES`] keynotes.
pub fn parse(text: &str) -> Result<Vec<Keynote>, ParseError> {
    let mut out: Vec<Keynote> = Vec::new();
    let mut index = std::collections::HashMap::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_start_matches('\u{feff}');
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let mut cols = line.split('\t');
        let Some(key) = cols.next().and_then(clean_key) else { continue };
        let Some(text) = cols.next() else { return Err(ParseError::NoTab(i + 1)) };
        let parent = cols.next().and_then(clean_key);
        let keynote = Keynote { key, text: clean_text(text), parent };
        let full = out.len() >= MAX_KEYNOTES;
        match index.get(&keynote.key).and_then(|i| out.get_mut(*i)) {
            Some(slot) => *slot = keynote,
            None if full => return Err(ParseError::TooMany),
            None => {
                index.insert(keynote.key.clone(), out.len());
                out.push(keynote);
            }
        }
    }
    repair(&mut out);
    Ok(out)
}

/// Why a keynote file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The line (1-based) has a key and no tab after it.
    NoTab(usize),
    /// More than [`MAX_KEYNOTES`] keynotes.
    TooMany,
}

/// Fixes a keynote table read from a file: clean, distinct keys, bounded
/// text, at most [`MAX_KEYNOTES`], parents that exist and never the keynote
/// itself or a cycle. Returns the number of fixes.
pub fn repair(keynotes: &mut Vec<Keynote>) -> usize {
    let mut fixes = 0;
    let before = keynotes.len();
    let mut seen = std::collections::BTreeSet::new();
    keynotes.retain_mut(|k| {
        let Some(key) = clean_key(&k.key) else { return false };
        if key != k.key {
            k.key = key;
            fixes += 1;
        }
        let text = clean_text(&k.text);
        if text != k.text {
            k.text = text;
            fixes += 1;
        }
        seen.insert(k.key.clone())
    });
    keynotes.truncate(MAX_KEYNOTES);
    fixes += before - keynotes.len();
    let keys: std::collections::BTreeSet<String> = keynotes.iter().map(|k| k.key.clone()).collect();
    for k in keynotes.iter_mut() {
        let cleaned = k.parent.as_deref().and_then(clean_key).filter(|p| *p != k.key && keys.contains(p));
        if cleaned != k.parent {
            k.parent = cleaned;
            fixes += 1;
        }
    }
    // Break cycles: walk up from each keynote, bounded by the table size.
    let parents: std::collections::BTreeMap<String, Option<String>> =
        keynotes.iter().map(|k| (k.key.clone(), k.parent.clone())).collect();
    for k in keynotes.iter_mut() {
        let mut at = k.parent.clone();
        let mut steps = 0;
        while let Some(p) = at {
            if p == k.key || steps > parents.len() {
                k.parent = None;
                fixes += 1;
                break;
            }
            at = parents.get(&p).cloned().flatten();
            steps += 1;
        }
    }
    fixes
}

/// The keynote of `key` in `keynotes`.
pub fn find<'a>(keynotes: &'a [Keynote], key: &str) -> Option<&'a Keynote> {
    keynotes.iter().find(|k| k.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_keys_texts_and_parents() {
        let file = "# comment\n\n03\tConcrete\n03 30 00\tCast-in-place concrete\t03\n\nX\tbad parent\tnope\n";
        let k = parse(file).unwrap();
        assert_eq!(k.len(), 3);
        assert_eq!(
            k[1],
            Keynote { key: "03 30 00".into(), text: "Cast-in-place concrete".into(), parent: Some("03".into()) }
        );
        assert_eq!(k[2].parent, None, "a parent that is not in the file is dropped");
    }

    #[test]
    fn a_key_without_a_tab_is_an_error() {
        assert_eq!(parse("A\tok\nB no tab\n"), Err(ParseError::NoTab(2)));
    }

    #[test]
    fn repair_drops_duplicates_and_breaks_cycles() {
        let mut k = vec![
            Keynote { key: "A".into(), text: "a".into(), parent: Some("B".into()) },
            Keynote { key: "B".into(), text: "b".into(), parent: Some("A".into()) },
            Keynote { key: "A".into(), text: "again".into(), parent: None },
            Keynote { key: "  ".into(), text: "no key".into(), parent: None },
        ];
        assert!(repair(&mut k) > 0);
        assert_eq!(k.len(), 2);
        assert!(k.iter().any(|x| x.parent.is_none()), "the cycle is broken");
    }
}
