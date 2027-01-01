class_name ZonePointers
extends Control
## Points to landing zones whose middle is outside the view: an arrow near the side of the screen
## for each direction, and how many zones lie that way. Pressing one shows the nearest of them.
## Arrows in another colour, with chevrons, lead to where enemies come from, also under a panel.
## They lie over the map and under the panels, and never where a panel would hide them.

## Sent with the place on the ground to look at.
signal pressed(place: Vector3)

## A finger needs this much, at any text size.
const LEAST_SIZE := 48.0
## Free space wanted beside panels.
const GAP := 4.0
## How far apart the places are that it tries, from the side of the screen inwards.
const STEP := 8.0
## How far inwards it goes before it looks beside that line too. Further in, an arrow would seem
## to belong to something in the middle of the map.
const FAR_IN := 64.0
## How far apart the places are then.
const WIDE_STEP := 16.0
## Zones share an arrow if their directions are closer than this, as a cosine.
const SAME_WAY := 0.85

var _arrows: Array[Arrow] = []
## Everything that decided where the arrows went the last time.
var _last := []
## Places that no panel covers, and what they were worked out for. Kept, because moving the map
## asks again every frame, and panels rarely change.
var _free: Array[Rect2] = []
var _free_for := []


func _ready() -> void:
	mouse_filter = MOUSE_FILTER_IGNORE


## Safe to call every frame: it only works when something has changed. `covered` are the parts of
## the screen under panels, and `room` is the part without cameras and rounded corners. They keep
## off `outpost`, its part of the screen, or at least off its middle, because a tap there sends
## crews to safety. Without another place, there is no arrow. Enemies come from `ways_in`.
func follow(places: Array, camera: Camera3D, covered: Array[Rect2], room: Rect2, outpost := Rect2(),
		ways_in: Array[Vector3] = []) -> void:
	# A copy, because the map adds the arrows to its own list afterwards.
	var state := [places, camera.global_transform, camera.fov, covered.duplicate(), room, outpost, ways_in, TextSize.factor, Palette.shown(Palette.DANGER)]
	if state == _last:
		return
	_last = state
	var groups: Array[Dictionary] = []
	# Slag comes first, because it hits sooner.
	_add_groups(groups, places, false, camera, covered, room, outpost)
	_add_groups(groups, ways_in, true, camera, covered, room, outpost)
	while _arrows.size() < groups.size():
		var arrow := Arrow.new()
		arrow.pressed.connect(func() -> void: pressed.emit(arrow.place))
		add_child(arrow)
		_arrows.append(arrow)
	for i in _arrows.size():
		_arrows[i].visible = i < groups.size()
		if _arrows[i].visible:
			_arrows[i].show_group(groups[i])


## The parts of the screen that they cover.
func covers() -> Array[Rect2]:
	var found: Array[Rect2] = []
	for arrow in _arrows:
		if arrow.is_visible_in_tree():
			found.append(arrow.get_global_rect())
	return found


## Adds one entry for each arrow: its `rect`, the `way` it points, how `many` places it stands for,
## the `place` of the nearest, and whether those are where `enemies` come from.
func _add_groups(groups: Array[Dictionary], places: Array, enemies: bool, camera: Camera3D,
		covered: Array[Rect2], room: Rect2, outpost: Rect2) -> void:
	var screen := camera.get_viewport().get_visible_rect()
	var outside := places.filter(func(place: Vector3) -> bool:
		if camera.is_position_behind(place):
			return true
		var at := camera.unproject_position(place)
		# A landing zone has a wide ring, but the way in is one spot, which a panel can hide.
		return not screen.has_point(at) or enemies and covered.any(func(part: Rect2) -> bool: return part.has_point(at)))
	var looking_at := (camera as MapCamera).looking_at()
	outside.sort_custom(func(a: Vector3, b: Vector3) -> bool:
		return a.distance_squared_to(looking_at) < b.distance_squared_to(looking_at))
	var arrows: Array[Rect2] = []
	arrows.assign(groups.map(func(group: Dictionary) -> Rect2: return group.rect))
	for place: Vector3 in outside:
		var way := _way_to(place, camera)
		var same := groups.filter(func(group: Dictionary) -> bool: 
			return group.enemies == enemies and group.way.dot(way) > SAME_WAY)
		if not same.is_empty():
			same[0].many += 1
			continue
		var rect := Rect2()
		# Close by, the outpost can fill the screen. Then only its middle is kept free.
		for kept_free: Rect2 in [outpost, outpost.intersection(Rect2(outpost.get_center(), Vector2.ZERO).grow(LEAST_SIZE))]:
			if not rect.has_area():
				rect = _free_place(way, covered, arrows + ([kept_free] as Array[Rect2]) if kept_free.has_area() else arrows, room)
		if rect.has_area():
			groups.append({"rect": rect, "way": way, "many": 1, "place": place, "enemies": enemies})
			arrows.append(rect)


## The direction on the screen from its middle, also for a place behind the camera.
func _way_to(place: Vector3, camera: Camera3D) -> Vector2:
	var seen := camera.global_transform.affine_inverse() * place
	var way := Vector2(seen.x, -seen.y)
	return way.normalized() if not way.is_zero_approx() else Vector2.DOWN


## Where a line that way leaves the `room`, or the first place a little further in that is
## free. Otherwise it is the closest free place to where the line ends, or an empty one.
func _free_place(way: Vector2, covered: Array[Rect2], arrows: Array[Rect2], room: Rect2) -> Rect2:
	var side := Vector2.ONE * LEAST_SIZE * maxf(1.0, TextSize.factor * 0.75)
	var half := (room.size - side) / 2.0
	var far := minf(half.x / maxf(absf(way.x), 0.001), half.y / maxf(absf(way.y), 0.001))
	var end := room.get_center() + way * far - side / 2.0
	var least := maxf(far - FAR_IN, 0.0)
	while far >= least:
		var rect := Rect2(room.get_center() + way * far - side / 2.0, side)
		if _is_free(rect, arrows) and _is_free(rect, covered):
			return rect
		far -= STEP
	var best := Rect2()
	var nearest := INF
	for rect in _free_places(side, covered, room):
		var off := rect.position.distance_squared_to(end)
		if off < nearest and _is_free(rect, arrows):
			nearest = off
			best = rect
	return best


func _free_places(side: Vector2, covered: Array[Rect2], room: Rect2) -> Array[Rect2]:
	if _free_for == [side, covered, room]:
		return _free
	_free_for = [side, covered.duplicate(), room]
	_free = []
	for y in range(0, int(room.size.y - side.y) + 1, int(WIDE_STEP)):
		for x in range(0, int(room.size.x - side.x) + 1, int(WIDE_STEP)):
			var rect := Rect2(room.position + Vector2(x, y), side)
			if _is_free(rect, covered):
				_free.append(rect)
	return _free


func _is_free(rect: Rect2, taken: Array[Rect2]) -> bool:
	for part in taken:
		if part.grow(GAP).intersects(rect):
			return false
	return true


## A round button with a point on the side where the zones are. It shows a small ring like the one
## on the map, or how many there are. For enemies, it shows the chevrons of their way.
class Arrow:
	extends Button

	var place := Vector3.ZERO

	var _way := Vector2.RIGHT
	var _many := 1
	var _enemies := false


	func _init() -> void:
		flat = true
		# It moves with the map, so keys use the list of everything on the map instead.
		focus_mode = FOCUS_NONE
		for style: StringName in [&"normal", &"hover", &"pressed", &"disabled", &"focus"]:
			add_theme_stylebox_override(style, StyleBoxEmpty.new())


	func show_group(group: Dictionary) -> void:
		place = group.place
		_way = group.way
		_many = group.many
		_enemies = group.enemies
		tooltip_text = tr("screen.wave_outside") if _enemies else tr_n("screen.zones_outside", "screen.zones_outside.many", _many).format({"count": _many})
		size = group.rect.size
		global_position = group.rect.position
		queue_redraw()


	func _draw() -> void:
		var middle := size / 2.0
		var reach := size.x / 2.0
		var colour := Palette.shown(Palette.MACHINE if _enemies else Palette.DANGER)
		var disc := reach * 0.68
		for layer: Array in [[Palette.ASH_DARK, 0.0], [colour, 2.5]]:
			var inset: float = layer[1]
			var across := _way.orthogonal() * (disc * 0.72 - inset)
			draw_circle(middle, disc - inset, layer[0])
			draw_colored_polygon(PackedVector2Array([middle + _way * (reach - inset * 1.5),
					middle + _way * disc * 0.6 + across, middle + _way * disc * 0.6 - across]), layer[0])
		draw_circle(middle, disc - 5.0, Palette.ASH_DARK)
		if _enemies:
			# They point the way the enemies walk, which is from there to here.
			for along: float in [-0.3, 0.1]:
				var tip := middle - _way * disc * (along + 0.25)
				var back := _way * disc * 0.3
				var wide := _way.orthogonal() * disc * 0.4
				draw_polyline(PackedVector2Array([tip + back + wide, tip, tip + back - wide]), colour, 3.0, true)
			return
		if _many == 1:
			draw_arc(middle, disc * 0.35, 0.0, TAU, 24, colour, 3.0, true)
			return
		var font := get_theme_font(&"font")
		var font_size := mini(get_theme_font_size(&"font_size"), roundi(disc * 1.3))
		var width := font.get_string_size(str(_many), HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x
		var base := middle + Vector2(-width / 2.0, (font.get_ascent(font_size) - font.get_descent(font_size)) / 2.0)
		draw_string(font, base, str(_many), HORIZONTAL_ALIGNMENT_LEFT, -1, font_size, Palette.HULL_LIGHT)
