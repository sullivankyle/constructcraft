-- Tests of the weld_symbols plugin: `ccad plugins test plugins/weld_symbols`.
local t = ccad.test

local function drafting()
  return ccad.run("view_create", { kind = "drafting", name = "Detail" }).id
end

-- The pieces of the symbol's type, by kind.
local function pieces(type_name)
  local def = ccad.run("component_get", { type = type_name }).def
  local strokes, texts = {}, {}
  for _, p in ipairs(def.sheet) do
    if p.shape.Stroke then strokes[#strokes + 1] = p.shape.Stroke end
    if p.shape.Text then texts[#texts + 1] = p.shape.Text end
  end
  return strokes, texts
end

-- Closed three-point strokes with no fill: the fillet triangles.
local function open_triangles(strokes)
  local n = 0
  for _, s in ipairs(strokes) do
    if #s.points == 3 and not s.closed and s.fill == nil then n = n + 1 end
  end
  return n
end

function test_a_fillet_on_both_sides_draws_the_line_two_triangles_and_sizes()
  local view = drafting()
  local out = ccad.run("weld_symbols__weld_symbol_create", {
    view = view, at = { 0, 0 }, leader_end = { 0.1, 0.1 }, type = "fillet", arrow_side = "1/4", other_side = "1/4",
  })
  t.ok(out.id, "a placed symbol")
  t.eq(out.type, "Weld 1")
  local strokes, texts = pieces(out.type)
  -- The reference line runs away from the arrow: from the leader's end to the right.
  local line = strokes[1]
  t.eq(#line.points, 2, "the reference line")
  t.near(tonumber(line.points[1].v), 0, 1e-12)
  t.near(tonumber(line.points[2].v), 0, 1e-12, "horizontal")
  t.ok(tonumber(line.points[2].u) > 0, "away from the arrow")
  t.eq(open_triangles(strokes), 2, "a fillet below and one above")
  t.eq(#texts, 2, "two sizes")
  for _, text in ipairs(texts) do t.eq(text.text, "1/4") end
  local below, above = tonumber(texts[1].y), tonumber(texts[2].y)
  t.ok(below < 0 and above > 0, "arrow side below, other side above")
  t.ok(ccad.run("element_get", { id = out.id }), "the placed element")
  -- One undo step takes away the element and its type.
  ccad.run("undo", {})
  t.eq(ccad.try("element_get", { id = out.id }), nil, "no element")
  t.eq(ccad.try("component_get", { type = out.type }), nil, "no type")
end

function test_flags_and_tail_add_their_marks_and_names_do_not_repeat()
  local view = drafting()
  local first = ccad.run("weld_symbols__weld_symbol_create", { view = view, at = { 0, 0 }, leader_end = { 1, 0.5 }, arrow_side = true })
  local plain = #pieces(first.type)
  local out = ccad.run("weld_symbols__weld_symbol_create", {
    view = view, at = { 0, 0 }, leader_end = { 1, 0.5 }, arrow_side = "6", all_around = true, field = true, tail = "E70XX",
  })
  t.eq(out.type, "Weld 2")
  local strokes, texts = pieces(out.type)
  -- Circle, flag staff and flag, and the tail.
  t.eq(#strokes, plain + 4)
  t.eq(texts[#texts].text, "E70XX")
end

function test_bad_arguments_are_refused()
  local view = drafting()
  t.fails(function()
    ccad.run("weld_symbols__weld_symbol_create", { view = view, at = { 0, 0 }, leader_end = { 1, 1 } })
  end, "arrow_side, other_side or both")
  t.fails(function()
    ccad.run("weld_symbols__weld_symbol_create", { view = view, at = { 0, 0 }, leader_end = { 1, 1 }, arrow_side = true, type = "spot" })
  end, "type")
end
