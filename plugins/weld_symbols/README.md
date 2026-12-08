# Weld symbols

A ConstructCraft plugin that draws welding symbols in 2D views (plans,
sections, elevations, drafting views) as detail components.

`weld_symbols__weld_symbol_create {view, at, leader_end, type, arrow_side, other_side, all_around, field, tail}`

- `at`: where the arrow touches the joint; `leader_end`: where the leader meets
  the reference line, which runs away from the joint.
- `type`: `fillet` (default), `square`, `v_groove` or `bevel`.
- `arrow_side` / `other_side`: the size text of the weld on that side (`"1/4"`),
  or `true` for a weld with no size; leave one out for no weld there. The arrow
  side is drawn below the line, the other side above.
- `all_around` (circle), `field` (flag) and `tail` (with its text).

Each call makes a detail component type (`Weld 1`, `Weld 2`…) and places it,
in one undo step. Sizes are paper millimeters at the view's scale.

Tests: `ccad plugins test plugins/weld_symbols`.
