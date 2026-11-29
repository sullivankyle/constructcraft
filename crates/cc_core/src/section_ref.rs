//! Section marks that reference another view.
//!
//! A live section cuts the model; a *reference section* is only its mark:
//! a line with a head at each end, drawn in a parent view (a floor or
//! ceiling plan, a section, an elevation, a detail view or a drafting
//! view) and standing for another existing view, typically a 2D detail
//! drawn in a drafting view, or a plan, section, elevation or detail view.
//! Its heads read that view's number on its sheet and the sheet's number,
//! and opening the mark opens the view.
//!
//! Many marks, in one view or in several, may stand for the same view, so
//! a mark is an element the parent view owns (`ElementKind::SectionReference`,
//! category `ViewMark`, its type a section mark type that says how it is
//! drawn), not a value on the target view as a callout is. Deleting the
//! parent deletes its marks (as any view-owned element); deleting the
//! target deletes every mark standing for it
//! ([`crate::EditCtx::remove_view`]); repair drops marks whose view or
//! target is missing or of the wrong kind.

use crate::{ElementId, Project, View, ViewId, ViewKind};
use glam::DVec2;
use serde::{Deserialize, Serialize};

/// Shortest line of a reference mark, meters in its view.
pub const MIN_LENGTH: f64 = 0.01;
/// Largest coordinate of a reference mark's ends, meters from its view's origin.
pub const MAX_COORD: f64 = crate::callout::MAX_CROP;

/// A section mark in `view` standing for the view `target`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SectionReference {
    /// The view the mark is drawn in, which owns it.
    pub view: ViewId,
    /// The view the mark stands for.
    pub target: ViewId,
    /// The ends of the mark's line in the view's drawing coordinates; the
    /// heads look to the right of the line from `start` to `end`, as a live
    /// section's do.
    pub start: DVec2,
    pub end: DVec2,
}

impl SectionReference {
    /// Finite ends at least [`MIN_LENGTH`] apart, within [`MAX_COORD`].
    pub fn is_valid(&self) -> bool {
        self.start.is_finite()
            && self.end.is_finite()
            && self.start.distance(self.end) >= MIN_LENGTH
            && self.start.abs().max(self.end.abs()).max_element() <= MAX_COORD
    }

    /// The same mark looking the other way.
    pub fn flipped(&self) -> Self {
        SectionReference { start: self.end, end: self.start, ..*self }
    }
}

impl ViewKind {
    /// Whether views of this kind hold section marks that reference another
    /// view, and may be referenced by one: floor and ceiling plans, sections
    /// and elevations (the views that hold callouts, their detail views
    /// too) and drafting views. Not sheets, schedules, legends, diagrams or
    /// 3D views.
    pub fn takes_section_references(&self) -> bool {
        self.croppable() || matches!(self, ViewKind::Drafting { .. })
    }
}

impl Project {
    /// The marks standing for the view `target`, in id order.
    pub fn section_references_to(&self, target: ViewId) -> impl Iterator<Item = (ElementId, &SectionReference)> {
        self.elements.values().filter_map(move |e| match &e.kind {
            crate::ElementKind::SectionReference(r) if r.target == target => Some((e.id, r)),
            _ => None,
        })
    }

    /// The reference marks drawn in `view`, in id order.
    pub fn section_references_in(&self, view: ViewId) -> impl Iterator<Item = (ElementId, &SectionReference)> {
        self.elements.values().filter_map(move |e| match &e.kind {
            crate::ElementKind::SectionReference(r) if r.view == view => Some((e.id, r)),
            _ => None,
        })
    }

    /// Whether `r` fits the project: its view holds reference marks and its
    /// target is another view that may be referenced.
    pub fn section_reference_fits(&self, r: &SectionReference) -> bool {
        self.view(r.view).is_some_and(|v| v.kind.takes_section_references())
            && self.view(r.target).is_some_and(View::can_be_referenced)
            && r.view != r.target
    }
}

impl View {
    /// Whether a section mark may stand for this view (see
    /// [`ViewKind::takes_section_references`]).
    pub fn can_be_referenced(&self) -> bool {
        self.kind.takes_section_references()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_checked_and_flipped() {
        let r = SectionReference { view: ViewId(1), target: ViewId(2), start: DVec2::ZERO, end: DVec2::new(3.0, 0.0) };
        assert!(r.is_valid());
        let f = r.flipped();
        assert_eq!((f.start, f.end), (r.end, r.start));
        assert!(!SectionReference { end: DVec2::ZERO, ..r }.is_valid(), "no length");
        assert!(!SectionReference { end: DVec2::new(f64::NAN, 0.0), ..r }.is_valid());
        assert!(!SectionReference { end: DVec2::splat(1e9), ..r }.is_valid());
    }
}
