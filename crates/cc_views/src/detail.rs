//! Detail lines in the view they belong to: each curve as short segments
//! in its style's own pen (width, color, dash pattern; built-in or one of
//! the project's line styles), on top of the model's linework. View
//! graphics override them like any line.

use crate::drawing::{Drawing2D, LineStyle, Pen, Prim};
use crate::notes::{SymbolPens, symbol_at, symbol_fill};
use cc_core::detail::{DetailLine, LineStyleRef, LineStyles};
use cc_core::{ElementId, ElementKind, LeaderSymbol, Project, ViewId};

/// The pen of a line style.
pub fn pen(style: LineStyleRef, styles: &LineStyles) -> Pen {
    let (weight, color, pattern) = style.pen(styles);
    Pen { color: Some(color), weight: Some(weight), pattern: Some(pattern), halftone: false, layer: None }
}

/// Length of a detail line's end symbol on paper, millimeters.
pub const SYMBOL_MM: f64 = 2.5;

/// Draw one detail line, at 1:`scale` (for the size of its end symbols).
pub fn draw(d: &mut Drawing2D, line: &DetailLine, styles: &LineStyles, scale: u32, id: Option<ElementId>) {
    let pen = Some(pen(line.style, styles));
    let points = line.curve.points();
    for w in points.windows(2) {
        d.prims.push(Prim::Line { a: w[0], b: w[1], style: LineStyle::Projection, element: id, pen });
    }
    // End symbols, pointing out along the curve's first and last segments.
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return };
    if first.distance(*last) < 1e-9 {
        return;
    }
    let len = SYMBOL_MM * f64::from(scale.max(1)) / 1000.0;
    let color = pen.and_then(|p| p.color);
    let pens = SymbolPens {
        stroke: (LineStyle::Projection, pen),
        tick: (LineStyle::Projection, pen),
        fill: symbol_fill(color),
    };
    let ends = [(line.start_symbol, points.get(1), *first), (line.end_symbol, points.iter().rev().nth(1), *last)];
    for (symbol, from, end) in ends {
        let Some(u) = from.and_then(|from| (end - *from).try_normalize()) else { continue };
        if symbol != LeaderSymbol::None {
            symbol_at(d, symbol, u, end, len, pens, id);
        }
    }
}

/// The detail lines of `view`.
pub fn lines(d: &mut Drawing2D, project: &Project, view: ViewId) {
    let scale = project.view(view).map_or(100, |v| v.scale);
    for e in project.elements.values() {
        if let ElementKind::DetailLine(l) = &e.kind
            && l.view == view
            && l.is_valid()
        {
            draw(d, l, &project.line_styles, scale, Some(e.id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::sketch::SketchCurve;
    use glam::DVec2;

    #[test]
    fn arcs_become_segments_in_the_style_pen() {
        let line = DetailLine::new(
            ViewId(1),
            SketchCurve::Circle { center: DVec2::ZERO, radius: 1.0 },
            cc_core::LineStyleRef::BuiltIn(cc_core::DetailStyle::Hidden),
        );
        let mut d = Drawing2D::default();
        draw(&mut d, &line, &Default::default(), 100, Some(ElementId(7)));
        assert!(d.prims.len() > 60);
        let Prim::Line { pen: Some(pen), element, .. } = &d.prims[0] else { panic!("a line") };
        assert_eq!(pen.pattern, Some(cc_core::LinePattern::ShortDash));
        assert_eq!(*element, Some(ElementId(7)));
    }

    #[test]
    fn an_end_symbol_draws_an_arrowhead_at_paper_size() {
        let mut line = DetailLine::new(
            ViewId(1),
            SketchCurve::Line { a: DVec2::ZERO, b: DVec2::new(2.0, 0.0) },
            Default::default(),
        );
        let fills = |line: &DetailLine| {
            let mut d = Drawing2D::default();
            draw(&mut d, line, &Default::default(), 100, None);
            d.prims
                .into_iter()
                .filter_map(|p| match p {
                    Prim::Fill { pts, .. } => Some(pts),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(fills(&line).is_empty(), "no symbols by default");
        line.end_symbol = LeaderSymbol::Arrow;
        let arrows = fills(&line);
        assert_eq!(arrows.len(), 1);
        // The tip on the end, 2.5 mm long at 1:100, pointing out along the line.
        assert!(arrows[0].iter().any(|p| p.distance(DVec2::new(2.0, 0.0)) < 1e-9));
        assert!(arrows[0].iter().all(|p| p.x <= 2.0 + 1e-9 && p.x >= 2.0 - 0.25 - 1e-9));
        line.start_symbol = LeaderSymbol::Dot;
        assert_eq!(fills(&line).len(), 2);
    }
}
