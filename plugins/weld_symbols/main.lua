-- Weld symbols: a welding symbol drawn as a detail component in a 2D view.
--
-- The symbol follows the usual welding-symbol layout: a leader from the
-- joint (its arrow) to one end of a horizontal reference line; the weld on
-- the arrow side is drawn below the line, the one on the other side above
-- it, each with its size to the left of the symbol (a fillet's or bevel's
-- vertical leg on the left); a circle where the leader meets the line for
-- all-around, a flag there for a field weld, and a tail with its text at
-- the far end. Sizes are paper millimeters, turned into meters at the
-- view's scale, so the symbol prints the same size in any view.

local TYPES = { "fillet", "square", "v_groove", "bevel" }

local LINE = 0.25 -- pen, paper mm
local TEXT = 2.5 -- text height
local H = 3.0 -- symbol height
local REF = 22.0 -- reference line length
local MID = 11.0 -- symbol center along it

local function contains(list, value)
  for _, v in ipairs(list) do
    if v == value then return true end
  end
  return false
end

-- A side's weld: nil for none, or its size text ("" for no size).
local function side(value, name)
  if value == nil or value == false then return nil end
  if value == true then return "" end
  if type(value) ~= "string" then
    error(name .. ": the weld's size as text (\"1/4\"), true for a weld with no size, or leave it out", 0)
  end
  if #value > 32 then error(name .. ": at most 32 characters", 0) end
  return value
end

-- The pieces of a symbol in paper mm, origin where the leader meets the
-- reference line; `arrow` is the arrow point relative to it.
local function pieces(spec, arrow)
  local out = {}
  local function stroke(points, closed, fill)
    local pts = {}
    for i, p in ipairs(points) do pts[i] = { u = p[1], v = p[2] } end
    out[#out + 1] = { kind = "stroke", points = pts, closed = closed or false, weight = LINE, fill = fill }
  end
  local function text(x, y, value, anchor)
    out[#out + 1] = { kind = "text", x = x, y = y, text = value, size = TEXT, anchor = anchor }
  end

  -- The reference line runs away from the arrow.
  local dir = arrow[1] > 0 and -1 or 1
  stroke({ { 0, 0 }, { dir * REF, 0 } })

  -- The leader and its arrowhead (3 mm long, 1 mm half-width).
  local len = math.sqrt(arrow[1] ^ 2 + arrow[2] ^ 2)
  if len > 1e-9 then
    stroke({ { 0, 0 }, arrow })
    local ux, uy = arrow[1] / len, arrow[2] / len
    local bx, by = arrow[1] - 3 * ux, arrow[2] - 3 * uy
    stroke({ arrow, { bx - uy, by + ux }, { bx + uy, by - ux } }, true, { 0, 0, 0 })
  end

  -- The weld symbol of each side: below the line for the arrow side (s = -1).
  local c = dir * MID
  local x0 = c - H / 2
  for _, w in ipairs({ { spec.arrow_side, -1 }, { spec.other_side, 1 } }) do
    local size, s = w[1], w[2]
    if size then
      if spec.type == "fillet" then
        stroke({ { x0, 0 }, { x0, s * H }, { x0 + H, 0 } })
      elseif spec.type == "square" then
        stroke({ { c - 0.6, 0 }, { c - 0.6, s * H } })
        stroke({ { c + 0.6, 0 }, { c + 0.6, s * H } })
      elseif spec.type == "v_groove" then
        stroke({ { c - H / 2, s * H }, { c, 0 }, { c + H / 2, s * H } })
      elseif spec.type == "bevel" then
        stroke({ { x0, s * H }, { x0, 0 }, { x0 + H, s * H } })
      end
      if size ~= "" then
        -- Left of the symbol; the baseline below the line on the arrow side.
        local y = s < 0 and -(H + TEXT) / 2 - 0.2 or (H - TEXT) / 2 + 0.4
        text(x0 - 0.8, y, size, "right")
      end
    end
  end

  -- All around: a circle where the leader meets the line.
  if spec.all_around then
    local circle = {}
    for i = 0, 23 do
      local a = i * math.pi / 12
      circle[#circle + 1] = { 1.5 * math.cos(a), 1.5 * math.sin(a) }
    end
    stroke(circle, true)
  end

  -- Field weld: a flag on a staff up from the same point, toward the tail.
  if spec.field then
    stroke({ { 0, 0 }, { 0, 5 } })
    stroke({ { 0, 5 }, { dir * 3, 4.25 }, { 0, 3.5 } }, true, { 0, 0, 0 })
  end

  -- The tail, with its text beyond it.
  if spec.tail then
    local x = dir * REF
    stroke({ { x + dir * 2.5, 2.5 }, { x, 0 }, { x + dir * 2.5, -2.5 } })
    if spec.tail ~= "" then
      text(x + dir * 3.5, -TEXT / 2, spec.tail, dir > 0 and "left" or "right")
    end
  end
  return out
end

-- Paper mm to meters at `scale`, for every coordinate and size of `list`.
local function to_meters(list, scale)
  local k = scale / 1000
  for _, p in ipairs(list) do
    if p.kind == "stroke" then
      for _, q in ipairs(p.points) do q.u, q.v = q.u * k, q.v * k end
    else
      p.x, p.y, p.size = p.x * k, p.y * k, p.size * k
    end
  end
  return list
end

-- A type name not used yet: "Weld 1", "Weld 2"...
local function free_name()
  local used = {}
  for _, t in ipairs(ccad.run("types_list", {})) do used[t.name] = true end
  for n = 1, 100000 do
    local name = "Weld " .. n
    if not used[name] then return name end
  end
  error("no free weld symbol name", 0)
end

local function point(v, name)
  if type(v) ~= "table" or type(v[1]) ~= "number" or type(v[2]) ~= "number" then
    error(name .. ": a point [x, y] in meters", 0)
  end
  return v
end

ccad.command {
  name = "weld_symbol_create",
  title = "Weld symbol",
  description = "Draw a welding symbol in a 2D view as a detail component (one undo step): a leader from the joint at `at` to the reference line starting at `leader_end`, running away from the joint; the weld `type` on the arrow side (below the line) and the other side (above), each given by its size text; all-around, field weld and a tail with its text. Sizes are drawn at the view's scale. Returns the placed element and its type.",
  params = {
    properties = {
      view = { type = "integer", ui = "view", title = "View", description = "The 2D view to draw it in." },
      at = { type = "array", ui = "point", title = "Arrow point", description = "Where the arrow touches the joint, [x, y] in meters." },
      leader_end = { type = "array", ui = "point", title = "Leader end", description = "Where the leader meets the reference line, [x, y] in meters." },
      type = {
        type = "string", enum = TYPES, title = "Weld",
        description = "The weld's symbol: fillet (default), square, v_groove or bevel.",
      },
      arrow_side = { title = "Arrow side", description = "The arrow side's weld: its size text (\"1/4\"), or true for one with no size; left out for none." },
      other_side = { title = "Other side", description = "The other side's weld, as arrow_side." },
      all_around = { type = "boolean", title = "All around", description = "Weld all around (a circle at the leader's end)." },
      field = { type = "boolean", title = "Field weld", description = "Welded in the field (a flag at the leader's end)." },
      tail = { type = "string", title = "Tail", description = "A tail, with this text after it (empty: the tail alone)." },
    },
    required = { "view", "at", "leader_end" },
  },
  run = function(args)
    local at, joint = point(args.at, "at"), point(args.leader_end, "leader_end")
    local kind = args.type or "fillet"
    if not contains(TYPES, kind) then
      error("type: one of " .. table.concat(TYPES, ", "), 0)
    end
    local spec = {
      type = kind,
      arrow_side = side(args.arrow_side, "arrow_side"),
      other_side = side(args.other_side, "other_side"),
      all_around = args.all_around == true,
      field = args.field == true,
      tail = args.tail,
    }
    if spec.tail ~= nil and (type(spec.tail) ~= "string" or #spec.tail > 64) then
      error("tail: text of at most 64 characters", 0)
    end
    if not spec.arrow_side and not spec.other_side then
      error("give arrow_side, other_side or both", 0)
    end
    local view = ccad.run("view_get", { view = args.view })
    local scale = tonumber(view.scale) or 100
    if scale <= 0 then scale = 100 end
    local k = 1000 / scale
    local arrow = { (at[1] - joint[1]) * k, (at[2] - joint[2]) * k }
    local name = free_name()
    ccad.run("detail_component_create", {
      name = name,
      description = "Weld symbol (" .. kind .. ")",
      pieces = to_meters(pieces(spec, arrow), scale),
    })
    local placed = ccad.run("detail_component_place", { view = args.view, type = name, position = joint })
    return { id = placed.id, type = name }
  end,
}
