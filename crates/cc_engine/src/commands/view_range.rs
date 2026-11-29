//! View ranges of floor plans (see [`cc_core::view_range`]): set on one
//! plan, on many at once or on every plan, shown by `view_get` and kept by
//! view templates.

use super::edit;
use crate::error::{EngineError, Result};
use crate::refs::{self, Ref};
use crate::registry::{Command, CommandKind};
use crate::session::Session;
use crate::t;
use cc_core::view_range::{MAX_OFFSET, RangeLevel, RangePlane, ViewRange};
use cc_core::{LevelId, Project, View, ViewId, ViewKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// One plane of a view range: its level and its offset from it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RangePlaneArg {
    /// `this` (the plan's own level), `above` or `below` (the next level up
    /// or down; none there: no limit), `unlimited`, or a level id or name.
    /// Left out: the plane keeps its level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Ref>,
    /// Meters above the level (negative: below). Left out: the plane keeps its offset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
}

/// The view range of a floor plan as commands take it. Fields left out keep
/// the plan's (a plan without a range starts from the default one: the top
/// at the level above, the bottom and the view depth at its own level).
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RangeArg {
    /// The top of the primary range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<RangePlaneArg>,
    /// The cut plane, meters above the plan's level (its cut height).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<f64>,
    /// The bottom of the primary range: below it the plan sees beyond (dashed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<RangePlaneArg>,
    /// The view depth: how far down the plan sees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<RangePlaneArg>,
}

/// The level a command names for a plane: a keyword or a level of the project.
fn range_level(p: &Project, r: &Ref) -> Result<RangeLevel> {
    if let Ref::Name(name) = r {
        match name.trim().to_ascii_lowercase().as_str() {
            "this" => return Ok(RangeLevel::This),
            "above" => return Ok(RangeLevel::Above),
            "below" => return Ok(RangeLevel::Below),
            "unlimited" => return Ok(RangeLevel::Unlimited),
            _ => {}
        }
    }
    Ok(RangeLevel::Level(refs::level(p, r)?))
}

/// `current` changed as `arg` says.
fn plane(p: &Project, current: RangePlane, arg: Option<&RangePlaneArg>, what: &str) -> Result<RangePlane> {
    let Some(arg) = arg else { return Ok(current) };
    let level = match &arg.level {
        Some(r) => range_level(p, r)?,
        None => current.level,
    };
    let offset = match arg.offset {
        Some(o) => refs::finite(o, what)?,
        None => current.offset,
    };
    if offset.abs() >= MAX_OFFSET {
        return Err(EngineError::invalid(format!("{what}: the offset is too large")));
    }
    Ok(RangePlane { level, offset })
}

/// The planes `arg` makes of `current` (its cut is not a plane: see [`apply_range`]).
pub(crate) fn apply_planes(p: &Project, current: ViewRange, arg: &RangeArg) -> Result<ViewRange> {
    Ok(ViewRange {
        top: plane(p, current.top, arg.top.as_ref(), "top")?,
        bottom: plane(p, current.bottom, arg.bottom.as_ref(), "bottom")?,
        depth: plane(p, current.depth, arg.depth.as_ref(), "depth")?,
    })
}

/// A cut height given to a range, checked.
pub(crate) fn cut_of(arg: &RangeArg, current: f64) -> Result<f64> {
    let cut = match arg.cut {
        Some(c) => refs::finite(c, "cut")?,
        None => current,
    };
    if cut.abs() >= MAX_OFFSET {
        return Err(EngineError::invalid("cut: the height is too large"));
    }
    Ok(cut)
}

/// Refused unless the range of a plan of `level` cut `cut` above it runs
/// down in order: top, cut plane, bottom, view depth.
pub(crate) fn check_order(p: &Project, range: &ViewRange, (level, cut): (LevelId, f64), name: &str) -> Result<()> {
    if range.heights(p, level, cut).is_ordered() {
        Ok(())
    } else {
        Err(EngineError::invalid(t!("msg-view-range-order", "view" => name)))
    }
}

/// The range and the cut height `arg` makes of floor plan `view`'s, checked.
pub(crate) fn apply_range(p: &Project, view: &View, arg: &RangeArg) -> Result<(ViewRange, f64)> {
    let ViewKind::FloorPlan { level, cut_height, .. } = view.kind else {
        return Err(EngineError::invalid(t!("msg-view-range-view")));
    };
    let range = apply_planes(p, view.range.unwrap_or_default(), arg)?;
    let cut = cut_of(arg, cut_height)?;
    check_order(p, &range, (level, cut), &view.name)?;
    Ok((range, cut))
}

/// A plane's level as commands name it.
fn level_json(level: RangeLevel) -> Value {
    match level {
        RangeLevel::This => json!("this"),
        RangeLevel::Above => json!("above"),
        RangeLevel::Below => json!("below"),
        RangeLevel::Unlimited => json!("unlimited"),
        RangeLevel::Level(id) => json!(id.0),
    }
}

/// The planes of a range, shaped like [`RangeArg`] (without the cut).
pub(crate) fn planes_json(range: &ViewRange) -> Value {
    let plane = |p: RangePlane| json!({ "level": level_json(p.level), "offset": p.offset });
    json!({ "top": plane(range.top), "bottom": plane(range.bottom), "depth": plane(range.depth) })
}

/// A floor plan's view range as `view_get` shows it, shaped like
/// [`RangeArg`] (null without one).
pub(crate) fn view_range_json(v: &View) -> Value {
    let (Some(range), ViewKind::FloorPlan { cut_height, .. }) = (v.range, &v.kind) else { return Value::Null };
    let mut out = planes_json(&range);
    if let Some(o) = out.as_object_mut() {
        o.insert("cut".into(), json!(cut_height));
    }
    out
}

/// The elevations a floor plan's view range stands for now, in order (null
/// for no limit, or without a range).
pub(crate) fn view_range_elevations_json(p: &Project, v: &View) -> Value {
    let Some(h) = v.range_heights(p) else { return Value::Null };
    let z = |z: f64| z.is_finite().then_some(z);
    json!({ "top": z(h.top), "cut": z(h.cut), "bottom": z(h.bottom), "depth": z(h.depth) })
}

/// The argument that sets a range to `range` (and leaves the cut).
pub fn range_arg(range: &ViewRange) -> RangeArg {
    let plane = |p: RangePlane| {
        let level = match p.level {
            RangeLevel::This => Ref::Name("this".into()),
            RangeLevel::Above => Ref::Name("above".into()),
            RangeLevel::Below => Ref::Name("below".into()),
            RangeLevel::Unlimited => Ref::Name("unlimited".into()),
            RangeLevel::Level(id) => Ref::Id(id.0),
        };
        Some(RangePlaneArg { level: Some(level), offset: Some(p.offset) })
    };
    RangeArg { top: plane(range.top), cut: None, bottom: plane(range.bottom), depth: plane(range.depth) }
}

/// The template a plan follows when it controls the plan's range (or its
/// cut height, when `cut` is to change).
fn controlling(p: &Project, v: &View, cut: bool) -> Option<String> {
    let t = p.template(v.template?)?;
    (t.include.view_range || (cut && t.include.cut_height)).then(|| t.name.clone())
}

/// Set the view range of floor plans, one, several or all at once: the
/// `top` and the `bottom` of the primary range, the `cut` plane and the view
/// `depth` below the bottom. Each plane is a `level` (`this`: the plan's own;
/// `above` or `below`: the next level; `unlimited`; or a level id or name)
/// and an `offset` from it in meters, so one range suits the plans of every
/// level. Fields left out keep each plan's (a plan without a range starts
/// from the default: the top at the level above, the bottom and the view
/// depth at its own level). A plan with a range also draws the columns,
/// beams, walls and floors of other levels that reach into it: cut across
/// its cut plane, in projection down to the bottom, dashed down to the view
/// depth; elements above the cut plane are not drawn, except beams and
/// columns, dashed (beams in structural plans as seen from below). Refused
/// unless top, cut, bottom and depth run down in that order. `clear` removes
/// the range: the plans draw only their own level again. Plans whose
/// template controls the range are refused, or skipped with `all` (and
/// listed in `skipped`). One undo step.
#[derive(Debug, Deserialize, Serialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ViewRangeSet {
    /// Floor plans: view ids or names.
    #[serde(default)]
    pub views: Vec<Ref>,
    /// Every floor plan of the project (and `views`).
    #[serde(default)]
    pub all: bool,
    /// The top of the primary range, e.g. `{"level": "above", "offset": 0}`.
    #[serde(default)]
    pub top: Option<RangePlaneArg>,
    /// The cut plane: meters above each plan's level (its cut height).
    #[serde(default)]
    pub cut: Option<f64>,
    /// The bottom of the primary range, e.g. `{"level": "this", "offset": 0}`.
    #[serde(default)]
    pub bottom: Option<RangePlaneArg>,
    /// The view depth, e.g. `{"level": "below", "offset": 0}` or `{"level": "unlimited"}`.
    #[serde(default)]
    pub depth: Option<RangePlaneArg>,
    /// Remove the range instead (no planes then).
    #[serde(default)]
    pub clear: bool,
}

impl Command for ViewRangeSet {
    const NAME: &'static str = "view_range_set";
    const KIND: CommandKind = CommandKind::Edit;
    fn run(self, s: &mut Session) -> Result<Value> {
        let p = s.project();
        let arg = RangeArg { top: self.top, cut: self.cut, bottom: self.bottom, depth: self.depth };
        if self.clear && arg != RangeArg::default() {
            return Err(EngineError::invalid("clear removes the range: give it no planes"));
        }
        let cut_given = arg.cut.is_some();
        let mut ids: Vec<ViewId> = Vec::new();
        for r in &self.views {
            let id = refs::view(p, r)?;
            let v = p.view(id).ok_or_else(|| EngineError::not_found("view"))?;
            if !v.kind.takes_range() {
                return Err(EngineError::invalid(t!("msg-view-range-view")));
            }
            if let Some(template) = controlling(p, v, cut_given) {
                return Err(EngineError::rejected(t!("msg-controlled-by-template", "template" => template)));
            }
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let mut skipped = Vec::new();
        if self.all {
            let rest: Vec<&View> = p.views.values().filter(|v| v.kind.takes_range() && !ids.contains(&v.id)).collect();
            for v in rest {
                match controlling(p, v, cut_given) {
                    Some(_) => skipped.push(v.id.0),
                    None => ids.push(v.id),
                }
            }
        } else if ids.is_empty() {
            return Err(EngineError::invalid("name the floor plans in views, or set all"));
        }
        let mut changes = Vec::new();
        for id in &ids {
            let v = p.view(*id).ok_or_else(|| EngineError::not_found("view"))?;
            let change = if self.clear { None } else { Some(apply_range(p, v, &arg)?) };
            changes.push((*id, change));
        }
        if !changes.is_empty() {
            edit(s, t!("tx-view-range"), |e| {
                for (id, change) in &changes {
                    let v = e.view_mut(*id).ok_or_else(|| EngineError::not_found("view"))?;
                    match change {
                        None => v.range = None,
                        Some((range, cut)) => {
                            v.range = Some(*range);
                            if let ViewKind::FloorPlan { cut_height, .. } = &mut v.kind {
                                *cut_height = *cut;
                            }
                        }
                    }
                }
                Ok(())
            })?;
        }
        let p = s.project();
        let views: Vec<Value> = changes
            .iter()
            .filter_map(|(id, _)| p.view(*id))
            .map(|v| json!({ "id": v.id.0, "name": v.name, "range": view_range_json(v) }))
            .collect();
        Ok(json!({ "views": views, "skipped": skipped }))
    }
}
