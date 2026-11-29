//! Section marks that reference a drafting view.
//!
//! A live section cuts the model; a *reference section* is only its mark:
//! a line with a head at each end, drawn in a parent view (a floor or
//! ceiling plan, a section or an elevation) and standing for an existing
//! drafting view, typically a 2D detail. Its heads read the drafting view's
//! number on its sheet and the sheet's number, and opening the mark opens
//! the drafting view.
//!
//! Many marks, in one view or in several, may stand for the same drafting
//! view, so a mark is an element the parent view owns
//! (`ElementKind::SectionReference`, category `ViewMark`, its type a
//! section mark type that says how it is drawn), not a value on the
//! drafting view as a callout is. Deleting the parent deletes its marks
//! (as any view-owned element); deleting the drafting view deletes every
//! mark standing for it ([`crate::EditCtx::remove_view`]); repair drops
//! marks whose view or drafting view is missing or of the wrong kind.

use crate::{ElementId, Project, View, ViewId, ViewKind};
use glam::DVec2;
use serde::{Deserialize, Serialize};

/// Shortest line of a reference mark, meters in its view.
pub const MIN_LENGTH: f64 = 0.01;
/// Largest coordinate of a reference mark's ends, meters from its view's origin.
pub const MAX_COORD: f64 = crate::callout::MAX_CROP;

/// A section mark in `view` standing for the drafting view `target`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SectionReference {
    /// The view the mark is drawn in, which owns it.
    pub view: ViewId,
    /// The drafting view the mark stands for.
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
    /// Whether views of this kind hold section marks that reference a
    /// drafting view: floor and ceiling plans, sections and elevations (the
    /// views that hold callouts).
    pub fn takes_section_references(&self) -> bool {
        self.croppable()
    }
}

impl Project {
    /// The marks standing for the drafting view `target`, in id order.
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
    /// target is a drafting view other than that view.
    pub fn section_reference_fits(&self, r: &SectionReference) -> bool {
        self.view(r.view).is_some_and(|v| v.kind.takes_section_references())
            && self.view(r.target).is_some_and(View::is_drafting)
            && r.view != r.target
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
