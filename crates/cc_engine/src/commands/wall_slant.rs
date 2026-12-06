//! Slanted walls (see [`cc_core::wall_slant`]): a wall whose whole body
//! leans by an angle from the vertical about its base. `wall_create` takes
//! `cross_section` and `slant_angle`, `element_set` patches the same fields
//! of `params`, and `element_get` shows the lean in `derived.slant`.
//!
//! Only straight walls that are not curtain walls lean, with no elevation
//! profile and no attached top; a slanted wall takes no reinforcement and
//! no framing yet. The commands that would give it one say so, through the
//! checks here.

use crate::error::{EngineError, Result};
use cc_core::wall_slant::{CrossSection, MAX_SLANT_DEG, angle_ok};
use cc_core::{ElementId, ElementTypeId, Project, Wall};
use serde_json::{Value, json};

/// The cross-section named (`Vertical` or `Slanted`, any case).
pub(crate) fn cross_section_arg(name: &str) -> Result<CrossSection> {
    match name.to_ascii_lowercase().as_str() {
        "vertical" => Ok(CrossSection::Vertical),
        "slanted" => Ok(CrossSection::Slanted),
        _ => Err(EngineError::invalid(format!("unknown cross section '{name}': give Vertical or Slanted"))),
    }
}

/// Whether `wall` of type `type_id` may stand as it says: its angle within
/// the limit, and, slanted, a straight wall that is no curtain wall, with
/// no profile or attached top and (`id`: the wall it already is) no
/// reinforcement or framing.
pub(crate) fn check_wall(p: &Project, id: Option<ElementId>, type_id: ElementTypeId, wall: &Wall) -> Result<()> {
    if !angle_ok(wall.slant_angle) {
        return Err(EngineError::invalid(format!(
            "the slant angle must be between -{MAX_SLANT_DEG} and {MAX_SLANT_DEG} degrees"
        )));
    }
    let curtain = p.element_type(type_id).is_some_and(|t| t.curtain().is_some());
    if let Some(why) = wall.slant_conflict(curtain) {
        return Err(EngineError::invalid(why));
    }
    if wall.cross_section == CrossSection::Vertical {
        return Ok(());
    }
    let Some(id) = id else { return Ok(()) };
    if p.rebar_of(id).next().is_some() {
        return Err(EngineError::invalid(format!(
            "wall {} is reinforced: a slanted wall takes no reinforcement yet",
            id.0
        )));
    }
    if p.wall_framing_of(id).is_some() {
        return Err(EngineError::invalid(format!("wall {} is framed: a slanted wall takes no framing yet", id.0)));
    }
    Ok(())
}

/// Refuse `what` (a sentence fragment: what slanted walls do not take)
/// when `id` is a slanted wall.
pub(crate) fn refuse(p: &Project, id: ElementId, what: &str) -> Result<()> {
    match p.element(id).and_then(|e| e.as_wall()) {
        Some(w) if w.cross_section == CrossSection::Slanted => {
            Err(EngineError::invalid(format!("wall {} is a slanted wall: {what}", id.0)))
        }
        _ => Ok(()),
    }
}

/// `derived.slant` of `element_get` for a slanted wall: its `angle` from
/// the vertical (degrees), how far its top stands out from its base along
/// its exterior normal (`offset`, meters), and its thickness square to
/// its faces (`normal_thickness`).
pub(crate) fn derived(p: &Project, e: &cc_core::Element, w: &Wall) -> Option<Value> {
    if !w.is_slanted() {
        return None;
    }
    let height = p.wall_height(e, w);
    let angle = w.slant_angle.to_radians();
    Some(json!({
        "angle": w.slant_angle,
        "offset": height * w.slant(),
        "normal_thickness": p.thickness_of(e) * angle.cos(),
    }))
}
