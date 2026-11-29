//! Section marks that reference a drafting view (see `cc_core::section_ref`).

use super::{add_element, created, edit};
use crate::error::{EngineError, Result};
use crate::refs::{self, Point, Ref, point};
use crate::registry::{Command, CommandKind};
use crate::session::Session;
use crate::t;
use cc_core::section_ref::{MAX_COORD, MIN_LENGTH, SectionReference};
use cc_core::view_mark::MarkKind;
use cc_core::{ElementKind, ElementType, ElementTypeId, Project, TypeData, ViewId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The drafting view `r` names, checked.
fn drafting_target(p: &Project, r: &Ref) -> Result<ViewId> {
    let id = refs::view(p, r)?;
    match p.view(id) {
        Some(v) if v.is_drafting() => Ok(id),
        _ => Err(EngineError::invalid(t!("msg-section-reference-target"))),
    }
}

/// A reference mark's ends and views fit: the ends finite, apart and in
/// range, the view one that holds marks, the target a drafting view.
pub(crate) fn check(p: &Project, r: &SectionReference) -> Result<()> {
    if !r.is_valid() {
        return Err(EngineError::invalid(format!(
            "the mark's ends must be finite, at least {MIN_LENGTH} m apart and within ±{MAX_COORD} m"
        )));
    }
    if !p.view(r.view).is_some_and(|v| v.kind.takes_section_references()) {
        return Err(EngineError::invalid(t!("msg-section-reference-view")));
    }
    if !p.view(r.target).is_some_and(|v| v.is_drafting()) || r.target == r.view {
        return Err(EngineError::invalid(t!("msg-section-reference-target")));
    }
    Ok(())
}

/// Draw a section mark that stands for an existing drafting view instead
/// of cutting the model (a typical detail drawn in 2D): a line between two
/// heads in a floor or ceiling plan, a section or an elevation, drawn as
/// its section mark type says, with no far extent. The heads read the
/// drafting view's number on its sheet and the sheet's number (its letter
/// over a dash while it is on no sheet), and a double click on the mark
/// opens the drafting view. Any number of marks, in one view or in several,
/// may stand for the same drafting view. The mark is an element of its view
/// (category `viewmark`): `element_set` moves its ends or changes its
/// `target` (`params`), `elements_delete` deletes it, deleting its view
/// deletes it, and deleting the drafting view deletes every mark standing
/// for it.
#[derive(Debug, Deserialize, Serialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct SectionReferenceCreate {
    /// The view the mark is drawn in (id or name): a floor or ceiling plan, a section or an elevation.
    pub view: Ref,
    /// The drafting view the mark stands for (id or name).
    pub target: Ref,
    /// Start of the mark's line, in the view's drawing coordinates (meters;
    /// in sections and elevations `y` is the height).
    pub start: Point,
    /// End of the line; the heads look to its right, seen from the start.
    pub end: Point,
    /// Section mark type the mark is drawn with, id or name (default: the
    /// project's first section mark type).
    #[serde(default, rename = "type")]
    pub type_ref: Option<Ref>,
}

impl Command for SectionReferenceCreate {
    const NAME: &'static str = "section_reference_create";
    const KIND: CommandKind = CommandKind::Edit;
    fn run(self, s: &mut Session) -> Result<Value> {
        let p = s.project();
        let view_id = refs::view(p, &self.view)?;
        let view = p.view(view_id).ok_or_else(|| EngineError::not_found("view"))?;
        let target = drafting_target(p, &self.target)?;
        let mark = SectionReference { view: view_id, target, start: point(self.start)?, end: point(self.end)? };
        check(p, &mark)?;
        let level = view
            .level()
            .or_else(|| p.levels.first().map(|l| l.id))
            .ok_or_else(|| EngineError::rejected("no levels"))?;
        let ty = match &self.type_ref {
            Some(r) => Some(super::view_marks::mark_type(p, MarkKind::Section, r)?),
            None => p.mark_types_of(MarkKind::Section).next().map(|t| t.id),
        };
        let id = edit(s, t!("tx-create-section-reference"), |e| {
            // A project with no section mark type gets one with the default style.
            let type_id = match ty {
                Some(t) => t,
                None => {
                    let id = ElementTypeId(e.alloc_id());
                    let data = TypeData::ViewMark { kind: MarkKind::Section, style: MarkKind::Section.default_style() };
                    let name = crate::i18n::tr(MarkKind::Section.template_key());
                    e.add_type(ElementType { id, name, data, info: Default::default(), uid: Default::default() })
                }
            };
            Ok(add_element(e, level, type_id, ElementKind::SectionReference(mark)))
        })?;
        Ok(created(s, id))
    }
}

/// The section marks that stand for drafting views: those drawn in `view`,
/// those standing for `target`, or all of them. Each gives its element id,
/// its view, its drafting view, its ends and what its heads read (`number`
/// and `sheet`).
#[derive(Debug, Deserialize, Serialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct SectionReferencesList {
    /// Only the marks drawn in this view (id or name).
    #[serde(default)]
    pub view: Option<Ref>,
    /// Only the marks standing for this drafting view (id or name).
    #[serde(default)]
    pub target: Option<Ref>,
}

impl Command for SectionReferencesList {
    const NAME: &'static str = "section_references_list";
    const KIND: CommandKind = CommandKind::Query;
    fn run(self, s: &mut Session) -> Result<Value> {
        let p = s.project();
        let view = self.view.as_ref().map(|r| refs::view(p, r)).transpose()?;
        let target = self.target.as_ref().map(|r| refs::view(p, r)).transpose()?;
        let out: Vec<Value> = p
            .elements
            .values()
            .filter_map(|e| match &e.kind {
                ElementKind::SectionReference(r) => Some((e.id, r)),
                _ => None,
            })
            .filter(|(_, r)| view.is_none_or(|v| r.view == v) && target.is_none_or(|t| r.target == t))
            .map(|(id, r)| {
                let labels = p.view(r.target).map(|v| cc_views::section_labels(p, v));
                json!({
                    "id": id.0,
                    "view": r.view.0,
                    "view_name": p.view(r.view).map(|v| v.name.as_str()),
                    "target": r.target.0,
                    "target_name": p.view(r.target).map(|v| v.name.as_str()),
                    "start": r.start.to_array(),
                    "end": r.end.to_array(),
                    "number": labels.as_ref().map(|l| l.0.as_str()),
                    "sheet": labels.as_ref().map(|l| l.1.as_str()),
                })
            })
            .collect();
        Ok(json!(out))
    }
}
