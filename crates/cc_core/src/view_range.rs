//! View ranges of floor plans: the heights a plan sees besides its cut
//! plane. The *top* and the *bottom* bound the primary range around the cut
//! plane, and the *view depth* reaches further down. Each is a level (the
//! plan's own, the next one above or below, a given one, or no limit) plus
//! an offset. The cut plane stays the plan's `cut_height` above its level.
//!
//! A plan with a range draws, besides its own level's elements as before,
//! the columns, beams, walls and floors of other levels that reach into it:
//! cut where they cross the cut plane, seen in projection between the
//! bottom and the cut, and dashed beyond the bottom, down to the view depth
//! (see [`Heights::band`]).

use crate::{LevelId, Project};
use serde::{Deserialize, Serialize};

/// The level a plane of a view range is measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RangeLevel {
    /// The plan's own level.
    #[default]
    This,
    /// The next level above the plan's (none above: no limit).
    Above,
    /// The next level below the plan's (none below: no limit).
    Below,
    /// A given level (gone: the plan's own).
    Level(LevelId),
    /// No limit: as high (the top) or as low (the bottom, the view depth)
    /// as the model goes.
    Unlimited,
}

/// One plane of a view range: a level and an offset from it, meters.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct RangePlane {
    #[serde(default)]
    pub level: RangeLevel,
    #[serde(default)]
    pub offset: f64,
}

impl RangePlane {
    /// The next level above, with no offset.
    pub fn level_above() -> Self {
        RangePlane { level: RangeLevel::Above, offset: 0.0 }
    }

    /// The elevation of the plane in a plan of `level`; `None` when it has
    /// no limit.
    pub fn elevation(&self, project: &Project, level: LevelId) -> Option<f64> {
        let base = match self.level {
            RangeLevel::This => Some(project.level_elevation(level)),
            RangeLevel::Above => project.level_above(level).map(|l| l.elevation),
            RangeLevel::Below => project.level_below(level).map(|l| l.elevation),
            RangeLevel::Level(id) => Some(project.level(id).map_or(project.level_elevation(level), |l| l.elevation)),
            RangeLevel::Unlimited => None,
        };
        base.map(|z| z + self.offset)
    }
}

/// The view range of a floor plan (see the [module](self)). The default
/// is the usual one: the top at the level above, the bottom and the view
/// depth at the plan's level.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ViewRange {
    #[serde(default = "RangePlane::level_above")]
    pub top: RangePlane,
    #[serde(default)]
    pub bottom: RangePlane,
    #[serde(default)]
    pub depth: RangePlane,
}

impl Default for ViewRange {
    fn default() -> Self {
        ViewRange { top: RangePlane::level_above(), bottom: RangePlane::default(), depth: RangePlane::default() }
    }
}

/// Largest offset of a plane from its level, meters.
pub const MAX_OFFSET: f64 = 1e4;

impl ViewRange {
    /// The range a new floor plan of `level` cut `cut_height` above it
    /// starts with: the bottom and the view depth at the level, the top at
    /// the level above, or on the cut plane when the level above is lower
    /// than it (levels closer together than the cut height), so it is
    /// always in order when made.
    pub fn for_plan(project: &Project, level: LevelId, cut_height: f64) -> Self {
        let cut = project.level_elevation(level) + cut_height;
        let top = match project.level_above(level) {
            Some(above) if above.elevation < cut && cut_height.abs() < MAX_OFFSET => {
                RangePlane { level: RangeLevel::This, offset: cut_height }
            }
            _ => RangePlane::level_above(),
        };
        ViewRange { top, ..ViewRange::default() }
    }

    /// The elevations of the range in a plan of `level` cut `cut_height`
    /// above it, as given (see [`Heights::ordered`]).
    pub fn heights(&self, project: &Project, level: LevelId, cut_height: f64) -> Heights {
        Heights {
            top: self.top.elevation(project, level).unwrap_or(f64::INFINITY),
            cut: project.level_elevation(level) + cut_height,
            bottom: self.bottom.elevation(project, level).unwrap_or(f64::NEG_INFINITY),
            depth: self.depth.elevation(project, level).unwrap_or(f64::NEG_INFINITY),
        }
    }

    /// Offsets that are not numbers (or beyond [`MAX_OFFSET`]) become 0, and
    /// a level that no longer `exists` the plan's own; returns how many.
    pub fn repair(&mut self, exists: impl Fn(LevelId) -> bool) -> usize {
        let mut n = 0;
        for plane in [&mut self.top, &mut self.bottom, &mut self.depth] {
            if !(plane.offset.is_finite() && plane.offset.abs() < MAX_OFFSET) {
                plane.offset = 0.0;
                n += 1;
            }
            if let RangeLevel::Level(id) = plane.level
                && !exists(id)
            {
                plane.level = RangeLevel::This;
                n += 1;
            }
        }
        n
    }
}

/// Where an element lies in a view range, by height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    /// Wholly above the cut plane (below the top).
    Above,
    /// Across the cut plane.
    Cut,
    /// Below the cut plane, reaching the bottom: seen in projection.
    Projection,
    /// Below the bottom, reaching the view depth: seen beyond (dashed).
    Beyond,
}

/// The elevations of a view range in one plan; the top and the bottom or
/// view depth may be infinite (no limit).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heights {
    pub top: f64,
    pub cut: f64,
    pub bottom: f64,
    pub depth: f64,
}

/// Elevations closer than this are one, meters.
const EPS: f64 = 1e-6;

impl Heights {
    /// Top ≥ cut ≥ bottom ≥ view depth (none of them NaN).
    pub fn is_ordered(&self) -> bool {
        self.top >= self.cut && self.cut >= self.bottom && self.bottom >= self.depth
    }

    /// The heights brought into order around the cut plane (levels moved
    /// after the range was set can leave a bottom over the cut): the top no
    /// lower than the cut, the bottom no higher, the view depth no higher
    /// than the bottom. A plane that is not a number is put on the cut plane.
    pub fn ordered(self) -> Self {
        let or_cut = |z: f64| if z.is_nan() { self.cut } else { z };
        let top = or_cut(self.top).max(self.cut);
        let bottom = or_cut(self.bottom).min(self.cut);
        let depth = or_cut(self.depth).min(bottom);
        Heights { top, cut: self.cut, bottom, depth }
    }

    /// Where an element whose body runs from `lo` up to `hi` lies, or `None`
    /// when it does not reach into the range: it must start below the top
    /// and reach above the view depth (or up to it, when `touching`: beams
    /// and floors sit with their top on a level, which a range down to that
    /// level still sees; walls and columns standing on it do not count).
    pub fn band(&self, (lo, hi): (f64, f64), touching: bool) -> Option<Band> {
        let below_top = lo < self.top - EPS;
        let reaches = if touching { hi >= self.depth - EPS } else { hi > self.depth + EPS };
        if !(below_top && reaches) {
            return None;
        }
        Some(if lo > self.cut {
            Band::Above
        } else if hi >= self.cut {
            Band::Cut
        } else if hi >= self.bottom - EPS {
            Band::Projection
        } else {
            Band::Beyond
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heights() -> Heights {
        Heights { top: 6.0, cut: 4.2, bottom: 3.0, depth: 0.0 }
    }

    #[test]
    fn bands_follow_the_planes() {
        let h = heights();
        assert_eq!(h.band((0.0, 9.0), false), Some(Band::Cut));
        assert_eq!(h.band((3.0, 4.0), false), Some(Band::Projection));
        assert_eq!(h.band((0.5, 2.5), false), Some(Band::Beyond));
        assert_eq!(h.band((5.0, 5.5), false), Some(Band::Above));
        // Standing on the top or ending on the view depth is outside.
        assert_eq!(h.band((6.0, 9.0), false), None);
        assert_eq!(h.band((-3.0, 0.0), false), None);
        // A beam whose top is on the view depth is seen.
        assert_eq!(h.band((-0.5, 0.0), true), Some(Band::Beyond));
        assert_eq!(h.band((f64::NAN, 1.0), true), None);
    }

    #[test]
    fn heights_are_ordered_around_the_cut() {
        let wrong = Heights { top: 1.0, cut: 4.2, bottom: 5.0, depth: f64::NAN };
        assert!(!wrong.is_ordered());
        let fixed = wrong.ordered();
        assert!(fixed.is_ordered());
        assert_eq!((fixed.top, fixed.bottom, fixed.depth), (4.2, 4.2, 4.2));
        assert_eq!(heights().ordered(), heights());
        let open = Heights { top: f64::INFINITY, cut: 1.2, bottom: 0.0, depth: f64::NEG_INFINITY };
        assert_eq!(open.ordered(), open);
    }

    #[test]
    fn new_plans_get_a_range_in_order() {
        let mut p = Project::from_template();
        let (ground, first) = (p.levels[0].id, p.levels[1].id);
        assert_eq!(ViewRange::for_plan(&p, ground, 1.2), ViewRange::default());
        // Levels closer together than the cut height: the top on the cut plane.
        p.levels[1].elevation = 0.6;
        let r = ViewRange::for_plan(&p, ground, 1.2);
        assert_eq!(r.top, RangePlane { level: RangeLevel::This, offset: 1.2 });
        assert!(r.heights(&p, ground, 1.2).is_ordered());
        // The highest level has no limit above.
        assert_eq!(ViewRange::for_plan(&p, first, 1.2), ViewRange::default());
        assert!(ViewRange::default().heights(&p, first, 1.2).is_ordered());
    }

    #[test]
    fn repair_resets_bad_offsets_and_gone_levels() {
        let mut r = ViewRange::default();
        r.top.offset = f64::NAN;
        r.depth = RangePlane { level: RangeLevel::Level(LevelId(99)), offset: 2e4 };
        assert_eq!(r.repair(|l| l != LevelId(99)), 3);
        assert_eq!(r.top, RangePlane::level_above());
        assert_eq!(r.depth, RangePlane::default());
        assert_eq!(r.repair(|_| true), 0);
    }
}
