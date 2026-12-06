//! Slanted walls: a wall whose whole body (every layer) leans by an angle
//! from the vertical about its base.
//!
//! A wall's `cross_section` is [`CrossSection::Vertical`] (the default) or
//! [`CrossSection::Slanted`], which leans it by `slant_angle` degrees from
//! the vertical (at most [`MAX_SLANT_DEG`] either way): positive toward its
//! exterior (left) face, negative toward its interior face. The lean is a
//! shear of the vertical wall: each point at height `h` above the wall's
//! base moves `h * tan(angle)` along the wall's left normal, so the base
//! stays on its location line and the layers keep their thicknesses
//! measured horizontally (as the plan shows them at any height; the
//! thickness square to the faces is `thickness * cos(angle)`). The volume
//! is the vertical wall's; a face's area is the vertical face's divided by
//! `cos(angle)`. Doors, windows and niches lean with the body.
//!
//! Only straight walls that are not curtain walls lean, with no elevation
//! profile and no attached top (the engine refuses the others; repair puts
//! such a wall back upright, and resets an angle that is not a number or
//! is past the limit).

use crate::Wall;
use serde::{Deserialize, Serialize};

/// The largest lean from the vertical, degrees either way.
pub const MAX_SLANT_DEG: f64 = 75.0;

/// How a wall's body stands across its length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CrossSection {
    /// Upright faces.
    #[default]
    #[serde(alias = "vertical")]
    Vertical,
    /// The whole body leans by the wall's `slant_angle`.
    #[serde(alias = "slanted")]
    Slanted,
}

impl CrossSection {
    pub const ALL: [CrossSection; 2] = [CrossSection::Vertical, CrossSection::Slanted];

    pub fn is_vertical(&self) -> bool {
        *self == CrossSection::Vertical
    }

    /// Its i18n key.
    pub fn key(self) -> &'static str {
        match self {
            CrossSection::Vertical => "wall-section-vertical",
            CrossSection::Slanted => "wall-section-slanted",
        }
    }
}

/// Whether a slant angle in degrees is one a wall may take.
pub fn angle_ok(deg: f64) -> bool {
    deg.is_finite() && deg.abs() <= MAX_SLANT_DEG
}

impl Wall {
    /// Whether the wall leans (slanted, by a nonzero angle).
    pub fn is_slanted(&self) -> bool {
        self.cross_section == CrossSection::Slanted && angle_ok(self.slant_angle) && self.slant_angle != 0.0
    }

    /// How far the body moves along the wall's left normal per meter of
    /// height: `tan(angle)`, 0 for an upright wall.
    pub fn slant(&self) -> f64 {
        if self.is_slanted() { self.slant_angle.to_radians().tan() } else { 0.0 }
    }

    /// What a vertical face's area is multiplied by on the leaning face: `1 / cos(angle)`.
    pub fn slant_area_factor(&self) -> f64 {
        if self.is_slanted() { 1.0 / self.slant_angle.to_radians().cos() } else { 1.0 }
    }

    /// Why this wall cannot lean, when it is slanted and something it has
    /// does not go with that (an i18n-free English sentence).
    pub fn slant_conflict(&self, curtain: bool) -> Option<&'static str> {
        if self.cross_section != CrossSection::Slanted {
            return None;
        }
        if curtain {
            Some("a curtain wall stands upright: its type makes no slanted wall")
        } else if self.spline.is_some() {
            Some("a spline wall stands upright: only straight walls lean")
        } else if self.bulge != 0.0 {
            Some("an arc wall stands upright: only straight walls lean")
        } else if self.profile.is_some() {
            Some("a wall with an elevation profile stands upright: remove the profile to slant it")
        } else if self.attach_top.is_some() {
            Some("a wall whose top is attached stands upright: detach its top to slant it")
        } else {
            None
        }
    }
}

impl crate::Project {
    /// Puts back upright the slanted walls that cannot lean, and resets
    /// angles that are not numbers or past [`MAX_SLANT_DEG`]; how many
    /// walls it changed.
    pub(crate) fn repair_wall_slants(&mut self) -> usize {
        let curtains: std::collections::BTreeSet<_> =
            self.types.values().filter(|t| t.curtain().is_some()).map(|t| t.id).collect();
        let mut repairs = 0;
        for e in self.elements.values_mut() {
            let curtain = curtains.contains(&e.type_id);
            let crate::ElementKind::Wall(w) = &mut e.kind else { continue };
            if !angle_ok(w.slant_angle) {
                w.slant_angle = 0.0;
                repairs += 1;
            }
            if w.slant_conflict(curtain).is_some() {
                w.cross_section = CrossSection::Vertical;
                repairs += 1;
            }
        }
        repairs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slant_is_the_tangent_of_the_angle() {
        let mut w = Wall { cross_section: CrossSection::Slanted, slant_angle: 45.0, ..Default::default() };
        assert!((w.slant() - 1.0).abs() < 1e-12);
        assert!((w.slant_area_factor() - 2f64.sqrt()).abs() < 1e-12);
        w.cross_section = CrossSection::Vertical;
        assert_eq!(w.slant(), 0.0);
        w.cross_section = CrossSection::Slanted;
        w.slant_angle = 80.0;
        assert_eq!(w.slant(), 0.0);
    }

    #[test]
    fn curved_and_attached_walls_do_not_lean() {
        let w = Wall { cross_section: CrossSection::Slanted, slant_angle: 10.0, ..Default::default() };
        assert_eq!(w.slant_conflict(false), None);
        assert!(w.slant_conflict(true).is_some());
        assert!(Wall { bulge: 0.3, ..w.clone() }.slant_conflict(false).is_some());
        assert!(Wall { attach_top: Some(crate::ElementId(1)), ..w.clone() }.slant_conflict(false).is_some());
        assert!(!angle_ok(f64::NAN) && !angle_ok(76.0) && angle_ok(-75.0));
    }
}
