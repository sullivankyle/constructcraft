# Component library

Component files (`.ccomp`) shipped with ConstructCraft. Load one with
`component_load` (or list them with `component_library_list` over this folder).

## detail

- **Break Line** — a zig-zag break line centered on its point; its `Length`
  (default 1 m) and `Zig` (the zig-zag's height, default 0.1 m) are instance
  parameters, set per element with `element_set` `overrides`.
- **Section Cut Marker** — one end of a local section cut: a filled triangle
  pointing down at its point under the letter A. Place one at each end of the
  cut (turn or mirror it to face the way you look); for another letter, edit
  the text piece of a copy (`component_sheet_piece_set`).
