//! The project's keynote table (see `cc_core::keynote`): loaded from a
//! keynote file and listed. Types point to a keynote by their `keynote` key;
//! tags and schedules show it with `{Keynote}` and `{KeynoteText}`, and a
//! keynote legend (`view_create` `keynote_legend`) lists those in use.

use super::edit;
use crate::error::{EngineError, Result};
use crate::registry::{Command, CommandKind};
use crate::session::Session;
use crate::t;
use cc_core::keynote::{Keynote, ParseError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Largest keynote file read, bytes.
const MAX_KEYNOTE_FILE_BYTES: u64 = 8 * 1024 * 1024;

fn keynote_json(k: &Keynote) -> Value {
    json!({ "key": k.key, "text": k.text, "parent": k.parent })
}

/// Load the project's keynote table from a keynote file, in one undo step,
/// replacing the table it had: plain text, one keynote per line, the key, a
/// tab, the text and optionally a tab and the key of the keynote that groups
/// it; blank lines and lines starting with `#` are skipped. Returns
/// `{count}`, the number of keynotes loaded.
#[derive(Debug, Deserialize, Serialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct KeynotesLoad {
    /// Path of the keynote file; or give `text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The keynote file's text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Command for KeynotesLoad {
    const NAME: &'static str = "keynotes_load";
    const KIND: CommandKind = CommandKind::Edit;
    const READS_FILES: bool = true;
    fn run(self, s: &mut Session) -> Result<Value> {
        let text = match (self.text, self.path) {
            (Some(text), _) => text,
            (None, Some(path)) => {
                s.require_read("path", std::path::Path::new(&path))?;
                cc_core::read_to_string_limited(std::path::Path::new(&path), MAX_KEYNOTE_FILE_BYTES)
                    .map_err(|e| EngineError::invalid(format!("{path}: {e}")))?
            }
            (None, None) => return Err(EngineError::invalid(t!("msg-keynotes-source"))),
        };
        let keynotes = cc_core::keynote::parse(&text).map_err(|e| match e {
            ParseError::NoTab(line) => EngineError::invalid(t!("msg-keynotes-no-tab", "line" => line)),
            ParseError::TooMany => {
                EngineError::invalid(t!("msg-keynotes-too-many", "max" => cc_core::keynote::MAX_KEYNOTES))
            }
        })?;
        let count = keynotes.len();
        edit(s, t!("tx-keynotes-load"), |e| {
            *e.keynotes_mut() = keynotes;
            Ok(())
        })?;
        Ok(json!({ "count": count }))
    }
}

/// The project's keynotes: each `key`, `text` and `parent` (the key of the
/// keynote that groups it, or null), in file order.
#[derive(Debug, Deserialize, Serialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct KeynotesList {}

impl Command for KeynotesList {
    const NAME: &'static str = "keynotes_list";
    const KIND: CommandKind = CommandKind::Query;
    fn run(self, s: &mut Session) -> Result<Value> {
        Ok(Value::Array(s.project().keynotes.iter().map(keynote_json).collect()))
    }
}
