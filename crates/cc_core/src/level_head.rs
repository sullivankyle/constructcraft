//! How an elevation or a section shows each level: the level's line across
//! the view and its heads (a symbol with the level's name and elevation) at
//! the line's ends. Each view keeps its own [`LevelHead`] per level in
//! [`crate::View::level_heads`]; a level with none is drawn as by default,
//! with its head at the end (the right) of its line.
//!
//! How the heads look is a level head type's (`TypeData::LevelHead`,
//! [`LevelHeadStyle`]: symbol, sizes, sign, layout): the view's own
//! ([`crate::View::level_head_type`]), else the project's first, else the
//! default style, the triangle levels have always drawn.

use crate::{ElementType, ElementTypeId, LevelId, TypeData, View, ViewKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Farthest a head's elbow moves it from its line, meters in the view.
pub const MAX_ELBOW: f64 = 1000.0;

/// Which ends of a level's line carry a head.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum LevelHeads {
    /// At the end (the right) only.
    #[default]
    End,
    /// At the start (the left) only.
    Start,
    /// At both ends.
    Both,
    /// None: the line alone.
    None,
}

impl LevelHeads {
    pub const ALL: [LevelHeads; 4] = [LevelHeads::End, LevelHeads::Start, LevelHeads::Both, LevelHeads::None];

    pub fn at_start(self) -> bool {
        matches!(self, LevelHeads::Start | LevelHeads::Both)
    }

    pub fn at_end(self) -> bool {
        matches!(self, LevelHeads::End | LevelHeads::Both)
    }

    /// The name commands read and write.
    pub fn code(self) -> &'static str {
        match self {
            LevelHeads::End => "end",
            LevelHeads::Start => "start",
            LevelHeads::Both => "both",
            LevelHeads::None => "none",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|h| h.code() == code)
    }

    /// Translation key of the choice's name.
    pub fn key(self) -> &'static str {
        match self {
            LevelHeads::End => "level-heads-end",
            LevelHeads::Start => "level-heads-start",
            LevelHeads::Both => "level-heads-both",
            LevelHeads::None => "level-heads-none",
        }
    }
}

/// How one elevation or section shows one level.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct LevelHead {
    /// The level is not drawn in this view (line and heads).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Which ends carry a head.
    #[serde(default, skip_serializing_if = "is_end")]
    pub heads: LevelHeads,
    /// How far the end head is moved up (negative: down) from the line,
    /// meters in the view, with an elbow leader back to it: so the heads of
    /// levels close together do not overlap.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub elbow: f64,
    /// The same for the start head.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub start_elbow: f64,
}

impl LevelHead {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_end(h: &LevelHeads) -> bool {
    *h == LevelHeads::End
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// Whether views of this kind draw the levels (elevations and sections).
pub fn shows_levels(kind: &ViewKind) -> bool {
    matches!(kind, ViewKind::Elevation { .. } | ViewKind::Section { .. })
}

/// Repair a view's level heads against the project's `levels`: heads of
/// missing levels or kept by views that draw no levels go, elbows out of
/// reach or not finite are reset, and heads left as the default are
/// removed. Returns how many problems were fixed.
pub fn repair_view_level_heads(view: &mut View, levels: &BTreeSet<LevelId>) -> usize {
    let mut n = 0;
    let shown = shows_levels(&view.kind);
    let heads: &mut BTreeMap<LevelId, LevelHead> = &mut view.level_heads;
    heads.retain(|id, h| {
        if !(shown && levels.contains(id)) {
            n += 1;
            return false;
        }
        for e in [&mut h.elbow, &mut h.start_elbow] {
            if !(e.is_finite() && e.abs() <= MAX_ELBOW) {
                *e = 0.0;
                n += 1;
            }
        }
        !h.is_default()
    });
    n
}

/// Smallest and largest symbol and text size of a level head type, paper millimeters.
pub const MIN_SIZE: f64 = 0.5;
pub const MAX_SIZE: f64 = 50.0;

/// The symbol at the end of a level's line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LevelSymbol {
    /// A triangle pointing down to the line, what levels have always drawn.
    #[default]
    Triangle,
    /// A circle on the line with two opposite quarters filled.
    Target,
    /// A circle on the line.
    Circle,
    /// The texts alone.
    None,
    /// A detail component's 2D pieces drawn at paper size (a component
    /// meter is a paper millimeter times 1000), centered on the line's end;
    /// its texts' `{Name}` and `{Elevation}` are the level's.
    Component(ElementTypeId),
}

/// Where a level head writes the level's name and elevation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LevelHeadLayout {
    /// The name above the line and the elevation below it.
    #[default]
    Across,
    /// The name over the elevation, both above the line.
    Above,
}

/// How a level head type draws the heads of levels in elevations and
/// sections. Sizes are paper millimeters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LevelHeadStyle {
    pub symbol: LevelSymbol,
    /// The symbol's height (a circle's diameter).
    pub symbol_size: f64,
    pub name_size: f64,
    pub elevation_size: f64,
    /// Write `+` before elevations above zero (`-` stays on those below).
    pub show_sign: bool,
    pub layout: LevelHeadLayout,
}

impl Default for LevelHeadStyle {
    /// The heads levels have always drawn.
    fn default() -> Self {
        Self {
            symbol: LevelSymbol::Triangle,
            symbol_size: 2.0,
            name_size: 2.5,
            elevation_size: 2.0,
            show_sign: true,
            layout: LevelHeadLayout::Across,
        }
    }
}

impl LevelHeadStyle {
    /// Bring sizes within [`MIN_SIZE`]..=[`MAX_SIZE`] (the default's when
    /// not finite); returns how many were fixed.
    pub fn repair(&mut self) -> usize {
        let base = Self::default();
        let mut n = 0;
        for (v, d) in [
            (&mut self.symbol_size, base.symbol_size),
            (&mut self.name_size, base.name_size),
            (&mut self.elevation_size, base.elevation_size),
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

/// Whether `ty` is a level head type.
pub fn is_level_head_type(ty: Option<&ElementType>) -> bool {
    matches!(ty.map(|t| &t.data), Some(TypeData::LevelHead { .. }))
}

/// Drop a view's level head type when it is gone, not a level head type,
/// or the view draws no levels; returns how many were fixed.
pub fn repair_view_level_head_type(view: &mut View, types: &BTreeMap<ElementTypeId, ElementType>) -> usize {
    match view.level_head_type {
        Some(t) if !(shows_levels(&view.kind) && is_level_head_type(types.get(&t))) => {
            view.level_head_type = None;
            1
        }
        _ => 0,
    }
}

impl crate::Project {
    /// The level head types, in id order.
    pub fn level_head_types(&self) -> impl Iterator<Item = &ElementType> {
        self.types.values().filter(|t| matches!(t.data, TypeData::LevelHead { .. }))
    }

    /// The style `view` draws its level heads with: its own type, else the
    /// project's first level head type, else the default style.
    pub fn level_head_style(&self, view: &View) -> LevelHeadStyle {
        let own = view.level_head_type.and_then(|id| self.element_type(id)).filter(|t| is_level_head_type(Some(t)));
        match own.or_else(|| self.level_head_types().next()).map(|t| &t.data) {
            Some(TypeData::LevelHead { style }) => *style,
            _ => LevelHeadStyle::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Direction, ViewId};

    #[test]
    fn styles_are_repaired_within_their_limits() {
        let mut s =
            LevelHeadStyle { symbol_size: f64::NAN, name_size: 0.0, elevation_size: 99.0, ..Default::default() };
        assert_eq!(s.repair(), 3);
        assert_eq!((s.symbol_size, s.name_size, s.elevation_size), (2.0, MIN_SIZE, MAX_SIZE));
        assert_eq!(s.repair(), 0);
    }

    #[test]
    fn a_view_drops_a_level_head_type_that_is_not_one() {
        let mut v = View::new(ViewId(1), "South", 100, ViewKind::Elevation { direction: Direction::South });
        let id = ElementTypeId(7);
        let ty = |data| ElementType { id, name: "T".into(), data, info: Default::default(), uid: Default::default() };
        v.level_head_type = Some(id);
        let mut types = BTreeMap::from([(id, ty(TypeData::LevelHead { style: LevelHeadStyle::default() }))]);
        assert_eq!(repair_view_level_head_type(&mut v, &types), 0);
        types.insert(id, ty(TypeData::Room {}));
        assert_eq!(repair_view_level_head_type(&mut v, &types), 1);
        assert_eq!(v.level_head_type, None);
    }

    #[test]
    fn repair_drops_missing_levels_and_bad_elbows() {
        let mut v = View::new(ViewId(1), "South", 100, ViewKind::Elevation { direction: Direction::South });
        v.level_heads.insert(LevelId(1), LevelHead { elbow: f64::NAN, hidden: true, ..Default::default() });
        v.level_heads.insert(LevelId(2), LevelHead { elbow: 0.5, ..Default::default() });
        v.level_heads.insert(LevelId(3), LevelHead { start_elbow: f64::INFINITY, ..Default::default() });
        let levels = BTreeSet::from([LevelId(1), LevelId(3)]);
        assert_eq!(repair_view_level_heads(&mut v, &levels), 3);
        assert_eq!(v.level_heads.len(), 1, "the level gone and the head left as the default go");
        assert_eq!(v.level_heads.get(&LevelId(1)), Some(&LevelHead { hidden: true, ..Default::default() }));
    }

    #[test]
    fn views_without_levels_keep_no_level_heads() {
        let mut v = View::new(ViewId(1), "Drafting", 10, ViewKind::Drafting {});
        v.level_heads.insert(LevelId(1), LevelHead { hidden: true, ..Default::default() });
        assert_eq!(repair_view_level_heads(&mut v, &BTreeSet::from([LevelId(1)])), 1);
        assert!(v.level_heads.is_empty());
    }

    #[test]
    fn heads_codes_round_trip() {
        for h in LevelHeads::ALL {
            assert_eq!(LevelHeads::from_code(h.code()), Some(h));
        }
    }
}
