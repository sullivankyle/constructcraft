//! Titles of views placed on sheets: under each viewport its name, its
//! scale and an underline, and with a viewport title type
//! (`TypeData::ViewportTitle`, [`ViewportTitleStyle`]) a bubble with the
//! drawing's number left of the name. A viewport keeps its own number
//! ([`crate::Viewport::number`]; empty: its place on the sheet), may hide
//! its title ([`crate::Viewport::hide_title`]) and may pick a type
//! ([`crate::Viewport::title_type`]; `None`: the project's first, else the
//! default style, the titles sheets have always drawn).

use crate::{ElementType, ElementTypeId, TypeData, View, ViewKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Smallest and largest bubble and text size, paper millimeters.
pub const MIN_SIZE: f64 = 0.5;
pub const MAX_SIZE: f64 = 50.0;
/// Most characters of a viewport's own number.
pub const MAX_NUMBER: usize = 16;

/// How a viewport title type draws the titles of viewports. Sizes are
/// paper millimeters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewportTitleStyle {
    /// A circle with the drawing's number left of the name.
    pub bubble: bool,
    /// The bubble's diameter.
    pub bubble_size: f64,
    /// Height of the number in the bubble.
    pub number_size: f64,
    /// Height of the view's name.
    pub name_size: f64,
    /// Height of the scale under the name.
    pub scale_size: f64,
    /// Write the scale (never for 3D views).
    pub show_scale: bool,
    /// A line under the name.
    pub underline: bool,
}

impl Default for ViewportTitleStyle {
    /// The titles sheets have always drawn.
    fn default() -> Self {
        Self {
            bubble: false,
            bubble_size: 10.0,
            number_size: 3.5,
            name_size: 3.0,
            scale_size: 2.2,
            show_scale: true,
            underline: true,
        }
    }
}

impl ViewportTitleStyle {
    /// Bring sizes within [`MIN_SIZE`]..=[`MAX_SIZE`] (the default's when
    /// not finite); returns how many were fixed.
    pub fn repair(&mut self) -> usize {
        let base = Self::default();
        let mut n = 0;
        for (v, d) in [
            (&mut self.bubble_size, base.bubble_size),
            (&mut self.number_size, base.number_size),
            (&mut self.name_size, base.name_size),
            (&mut self.scale_size, base.scale_size),
        ] {
            if !v.is_finite() {
                *v = d;
                n += 1;
            } else if !(MIN_SIZE..=MAX_SIZE).contains(v) {
                *v = v.clamp(MIN_SIZE, MAX_SIZE);
                n += 1;
            }
        }
        n
    }
}

/// Whether `ty` is a viewport title type.
pub fn is_viewport_title_type(ty: Option<&ElementType>) -> bool {
    matches!(ty.map(|t| &t.data), Some(TypeData::ViewportTitle { .. }))
}

/// A viewport's own number made one trimmed line of at most [`MAX_NUMBER`]
/// characters; returns whether it changed.
pub fn repair_number(number: &mut String) -> bool {
    let clean: String = number.chars().map(|c| if c.is_control() { ' ' } else { c }).take(MAX_NUMBER).collect();
    let clean = clean.trim().to_string();
    let changed = clean != *number;
    *number = clean;
    changed
}

/// Repair the viewports of a sheet: title types that are gone or not
/// viewport title types are dropped, numbers cleaned. Returns how many
/// were fixed.
pub fn repair_sheet_titles(sheet: &mut View, types: &BTreeMap<ElementTypeId, ElementType>) -> usize {
    let ViewKind::Sheet { viewports, .. } = &mut sheet.kind else { return 0 };
    let mut n = 0;
    for vp in viewports {
        if let Some(t) = vp.title_type
            && !is_viewport_title_type(types.get(&t))
        {
            vp.title_type = None;
            n += 1;
        }
        n += usize::from(repair_number(&mut vp.number));
    }
    n
}

impl crate::Project {
    /// The viewport title types, in id order.
    pub fn viewport_title_types(&self) -> impl Iterator<Item = &ElementType> {
        self.types.values().filter(|t| matches!(t.data, TypeData::ViewportTitle { .. }))
    }

    /// The style a viewport's title is drawn with: its own type, else the
    /// project's first viewport title type, else the default style.
    pub fn viewport_title_style(&self, vp: &crate::Viewport) -> ViewportTitleStyle {
        let own = vp.title_type.and_then(|id| self.element_type(id)).filter(|t| is_viewport_title_type(Some(t)));
        match own.or_else(|| self.viewport_title_types().next()).map(|t| &t.data) {
            Some(TypeData::ViewportTitle { style }) => *style,
            _ => ViewportTitleStyle::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ViewId, Viewport};
    use glam::DVec2;

    #[test]
    fn styles_are_repaired_within_their_limits() {
        let mut s =
            ViewportTitleStyle { bubble_size: f64::NAN, name_size: 0.0, scale_size: 99.0, ..Default::default() };
        assert_eq!(s.repair(), 3);
        assert_eq!((s.bubble_size, s.name_size, s.scale_size), (10.0, MIN_SIZE, MAX_SIZE));
        assert_eq!(s.repair(), 0);
    }

    #[test]
    fn sheets_drop_bad_title_types_and_clean_numbers() {
        let id = ElementTypeId(7);
        let ty = |data| ElementType { id, name: "T".into(), data, info: Default::default(), uid: Default::default() };
        let project = crate::Project::from_template();
        let mut sheet = project.views.values().find(|v| matches!(v.kind, ViewKind::Sheet { .. })).unwrap().clone();
        let ViewKind::Sheet { viewports, .. } = &mut sheet.kind else { panic!("sheet") };
        viewports.clear();
        viewports.push(Viewport {
            view: ViewId(2),
            center: DVec2::ZERO,
            number: " 3\n".into(),
            hide_title: false,
            title_type: Some(id),
        });
        let types = BTreeMap::from([(id, ty(TypeData::Room {}))]);
        assert_eq!(repair_sheet_titles(&mut sheet, &types), 2);
        let ViewKind::Sheet { viewports, .. } = &sheet.kind else { panic!("sheet") };
        assert_eq!((viewports[0].number.as_str(), viewports[0].title_type), ("3", None));
    }
}
