//! How elevations and sections show the levels: hide a level in one view,
//! choose which ends of its line carry a head, move a head up or down with
//! an elbow so the heads of levels close together do not overlap.

use super::edit;
use crate::error::{EngineError, Result};
use crate::refs::{self, Ref, finite};
use crate::registry::{Command, CommandKind};
use crate::session::Session;
use crate::t;
use cc_core::level_head::{LevelHead, LevelHeadStyle, LevelHeads, LevelSymbol, MAX_ELBOW, shows_levels};
use cc_core::tag::is_detail_component;
use cc_core::{ElementType, ElementTypeId, LevelId, Project, TypeData, View};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Adjust how an elevation or a section shows some levels, in one undo
/// step: hide them in this view (`hidden`) or show them again, put their
/// heads at the `end` of the line (the right, the default), at its
/// `start`, at `both` ends or at `none`, and move a head up (or down,
/// negative) from its line by an elbow (`elbow` for the end head,
/// `start_elbow` for the start head, meters in the view; `0` puts it back
/// on the line). `reset` puts the levels back as the view draws them by
/// default before the other fields apply. Each view keeps its own
/// settings; the category *Levels* of the view's graphics hides them all.
#[derive(Debug, Deserialize, Serialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct LevelHeadSet {
    /// Elevation or section id or name.
    pub view: Ref,
    /// The levels (ids or names).
    pub levels: Vec<Ref>,
    /// Hide the levels in this view, or show them again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
    /// Which ends carry a head: `end`, `start`, `both` or `none`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heads: Option<String>,
    /// How far the end head is moved up from the line, meters in the view (negative: down).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elbow: Option<f64>,
    /// How far the start head is moved up from the line, meters in the view (negative: down).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_elbow: Option<f64>,
    /// Put the levels back as the view draws them by default, before the other fields apply.
    #[serde(default)]
    pub reset: bool,
}

fn elbow(v: f64, what: &str) -> Result<f64> {
    let v = finite(v, what)?;
    if v.abs() > MAX_ELBOW {
        return Err(EngineError::invalid(format!("{what} stays within {MAX_ELBOW} m of the line")));
    }
    Ok(v)
}

impl Command for LevelHeadSet {
    const NAME: &'static str = "level_head_set";
    const KIND: CommandKind = CommandKind::Edit;
    fn run(self, s: &mut Session) -> Result<Value> {
        let p = s.project();
        let view = refs::view(p, &self.view)?;
        let current = p.view(view).ok_or_else(|| EngineError::not_found("view"))?;
        if !shows_levels(&current.kind) {
            return Err(EngineError::invalid("levels are drawn in elevations and sections"));
        }
        if self.levels.is_empty() {
            return Err(EngineError::invalid("give one level or more"));
        }
        let heads = match &self.heads {
            Some(code) => Some(
                LevelHeads::from_code(code)
                    .ok_or_else(|| EngineError::invalid(format!("heads is end, start, both or none, not {code:?}")))?,
            ),
            None => None,
        };
        let end_elbow = self.elbow.map(|v| elbow(v, "elbow")).transpose()?;
        let start_elbow = self.start_elbow.map(|v| elbow(v, "start_elbow")).transpose()?;
        let mut changed: Vec<(LevelId, LevelHead)> = Vec::new();
        for r in &self.levels {
            let level = refs::level(p, r)?;
            let mut h = if self.reset { LevelHead::default() } else { head(current, level) };
            if let Some(hidden) = self.hidden {
                h.hidden = hidden;
            }
            if let Some(heads) = heads {
                h.heads = heads;
            }
            if let Some(e) = end_elbow {
                h.elbow = e;
            }
            if let Some(e) = start_elbow {
                h.start_elbow = e;
            }
            changed.push((level, h));
        }
        edit(s, t!("tx-set-level-head"), |e| {
            let v = e.view_mut(view).ok_or_else(|| EngineError::not_found("view"))?;
            for (level, h) in &changed {
                if h.is_default() {
                    v.level_heads.remove(level);
                } else {
                    v.level_heads.insert(*level, *h);
                }
            }
            Ok(())
        })?;
        let p = s.project();
        let levels: Vec<Value> =
            changed.iter().filter_map(|(level, _)| p.view(view).map(|v| head_json(p, v, *level))).collect();
        Ok(json!({ "view": view.0, "levels": levels }))
    }
}

/// How `view` shows `level`.
pub fn head(view: &View, level: LevelId) -> LevelHead {
    view.level_heads.get(&level).copied().unwrap_or_default()
}

fn head_json(p: &Project, view: &View, level: LevelId) -> Value {
    let h = head(view, level);
    json!({
        "id": level.0,
        "name": p.level(level).map(|l| l.name.clone()),
        "hidden": h.hidden,
        "heads": h.heads.code(),
        "elbow": h.elbow,
        "start_elbow": h.start_elbow,
    })
}

/// How an elevation or a section shows each level, for `view_get` (`null`
/// for views that draw no levels).
pub fn view_level_heads_json(p: &Project, view: &View) -> Value {
    if !shows_levels(&view.kind) {
        return Value::Null;
    }
    p.levels.iter().map(|l| head_json(p, view, l.id)).collect()
}

/// The style is within its limits and a component symbol is a detail component.
pub(crate) fn check_style(p: &Project, style: &LevelHeadStyle) -> Result<()> {
    let mut copy = *style;
    if copy.repair() > 0 {
        return Err(EngineError::invalid(format!(
            "a level head's symbol_size, name_size and elevation_size are from {} to {} mm",
            cc_core::level_head::MIN_SIZE,
            cc_core::level_head::MAX_SIZE
        )));
    }
    if let LevelSymbol::Component(id) = style.symbol
        && !is_detail_component(p.element_type(id))
    {
        return Err(EngineError::invalid(format!("type {} is not a detail component", id.0)));
    }
    Ok(())
}

/// Create a level head type: how elevations and sections draw the heads of
/// levels. `style` changes the default style (the heads levels have always
/// drawn), shaped like `params.style` in `type_get`: `symbol` (`Triangle`,
/// pointing down to the line; `Target`, a circle with two opposite
/// quarters filled; `Circle`; `None`; or `{"Component": id}` of a detail
/// component drawn at paper size, a component meter being 1000 paper mm,
/// with `{Name}` and `{Elevation}` in its texts filled in), `symbol_size`
/// (its height, a circle's diameter), `name_size`, `elevation_size` (paper
/// mm), `show_sign` (`+` before elevations above zero; default true) and
/// `layout` (`Across`: the name above the line and the elevation below it;
/// `Above`: the name over the elevation, both above the line). An
/// elevation or a section draws its levels with its own type (`view_set`
/// `level_head_type`), else the project's first, else the default style;
/// `type_set` changes the type.
#[derive(Debug, Deserialize, Serialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct LevelHeadTypeCreate {
    /// Type name (default: the language's name for a level head).
    #[serde(default)]
    pub name: Option<String>,
    /// Fields of the style to change from the default.
    #[serde(default)]
    pub style: Option<Value>,
}

impl Command for LevelHeadTypeCreate {
    const NAME: &'static str = "level_head_type_create";
    const KIND: CommandKind = CommandKind::Edit;
    fn run(self, s: &mut Session) -> Result<Value> {
        let p = s.project();
        let base = LevelHeadStyle::default();
        let style: LevelHeadStyle = match &self.style {
            Some(patch) => {
                super::patch_value(&base, patch).map_err(|e| EngineError::invalid(format!("style: {}", e.message)))?
            }
            None => base,
        };
        check_style(p, &style)?;
        let taken = |n: &str| p.level_head_types().any(|t| t.name.trim() == n.trim());
        let name = match &self.name {
            Some(n) if n.trim().is_empty() || taken(n) => {
                return Err(EngineError::invalid(format!("the name '{n}' is empty or already used")));
            }
            Some(n) => n.trim().to_string(),
            None => {
                let base = t!("tpl-level-head");
                (1..1000)
                    .map(|i| if i == 1 { base.clone() } else { format!("{base} {i}") })
                    .find(|n| !taken(n))
                    .unwrap_or(base)
            }
        };
        let id = edit(s, t!("tx-create-level-head-type"), |e| {
            let id = ElementTypeId(e.alloc_id());
            let data = TypeData::LevelHead { style };
            Ok(e.add_type(ElementType { id, name, data, info: Default::default(), uid: Default::default() }))
        })?;
        Ok(super::types::type_out(s, id))
    }
}

/// The level head type `r` (an id or name; `None`: the project's first)
/// makes of an elevation's or a section's.
pub(crate) fn apply_level_head_type(p: &Project, v: &View, r: Option<&Ref>) -> Result<Option<ElementTypeId>> {
    if !shows_levels(&v.kind) {
        return Err(EngineError::invalid("only elevations and sections have a level head type"));
    }
    let Some(r) = r else { return Ok(None) };
    let id = match r {
        Ref::Name(n) => {
            let found: Vec<_> = p.level_head_types().filter(|t| t.name.trim() == n.trim()).map(|t| t.id).collect();
            match found.as_slice() {
                [id] => *id,
                [] => return Err(EngineError::not_found(format!("level head type '{n}'"))),
                _ => return Err(EngineError::invalid(format!("more than one level head type is named '{n}'"))),
            }
        }
        r => refs::element_type(p, r)?,
    };
    if !cc_core::level_head::is_level_head_type(p.element_type(id)) {
        return Err(EngineError::invalid(format!("type {} is not a level head type", id.0)));
    }
    Ok(Some(id))
}

/// An elevation's or a section's own level head type, as `view_get` shows
/// it (null for other views and for one drawn with the project's first).
pub(crate) fn view_level_head_type_json(p: &Project, v: &View) -> Value {
    match v.level_head_type.filter(|_| shows_levels(&v.kind)) {
        Some(id) => json!({"id": id.0, "name": p.type_name(id)}),
        None => Value::Null,
    }
}
