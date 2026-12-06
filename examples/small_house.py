# A small house built by a Python script (see docs/automation.md, "Python scripts").
# ccad --save-as house.ccad python examples/small_house.py width=8 depth=6
w = ccad.args.get("width", 8)
d = ccad.args.get("depth", 6)
h = 2.8

ccad.run("project_info_set", name="Small house", author="ccad")
corners = [[0, 0], [w, 0], [w, d], [0, d]]
outer = [ccad.run("wall_create", start=corners[i], end=corners[(i + 1) % 4], height=h)["id"] for i in range(4)]
# An inner wall a little past the middle, with a door near its north end.
split = w * 0.55
inner = ccad.run("wall_create", start=[split, 0], end=[split, d], height=h)["id"]
ccad.run("door_create", wall=outer[0], offset=w / 4)
ccad.run("door_create", wall=inner, offset=d * 0.75)
# Windows: one on the south wall, east of the door, and one centered on each other outer wall.
ccad.run("window_create", wall=outer[0], offset=w * 0.8)
for wall in outer[1:]:
    ccad.run("window_create", wall=wall)
ccad.run("floor_create", from_walls=True)
ccad.run("roof_create", from_walls=True, overhang=0.6)
ccad.run("room_create", point=[split / 2, d / 2], name="Living room")
ccad.run("room_create", point=[(split + w) / 2, d / 2], name="Bedroom")

rooms = ccad.run("elements_list", category="room")
print(f"{len(ccad.run('elements_list', category='wall'))} walls, {len(rooms)} rooms")
result = {"rooms": len(rooms)}
