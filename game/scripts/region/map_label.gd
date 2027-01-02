class_name MapLabel
extends Label3D
## Text on the map that keeps the size of the interface's text at any zoom and on any screen.

## Godot measures a fixed size label against the screen's height, so it must be undone.
const SCALE := 0.5
## How far a label may move, in lines. Further off, nobody could tell what it belongs to.
const REACH := 3.6
## The same for a label that others may push out of sight.
const SHORT_REACH := 1.2
## The same for rare metal, so that a crew beside it does not hide it, but a heap of it stays readable.
const RARE_REACH := 2.2
## The same, straight up or down, for one that starts under a button or panel, or hides others.
const REACH_FROM_UNDER := 7.0

## How many lines rising words may stack up.
const STACK := 8

## Where it goes when nothing else is there, in the label's own pixels.
var home := Vector2.ZERO:
	set(value):
		if home != value:
			home = value
			offset = value

## Whether it goes out of sight where there is no room, because others matter more.
var gives_way := false

## The same for one that looks as far for a place as others do, and only then goes.
var may_go := false

## How far one that gives way may move, in lines.
var short_reach := SHORT_REACH

## Whether nothing can be read through it, so it goes further to find a free place.
var hides_others := false

static var _moves: Array[Vector2] = []
## All that decided where the labels went the last time, and where that was.
static var _last_spread := []

var _measured := ""
var _size := Vector2.ZERO


## Moves labels that would cover each other, or lie under one of the `covered` parts of the
## screen, to the closest free place. Earlier ones go first and keep their places if they can.
## Where a crowd leaves no room, a label stays at home or, if others matter more, is not drawn.
## Words of something in view stay inside `room`, or inside the whole screen without one.
## Safe to call every frame: it only looks for places again when something has changed.
static func spread(labels: Array, camera: Camera3D, covered: Array[Rect2] = [], room := Rect2()) -> void:
	if _state(labels, camera, covered, room) == _last_spread:
		return
	_find_places(labels, camera, covered, room)
	_last_spread = _state(labels, camera, covered, room)


## Everything that `_find_places` reads or sets. Anything new that it reads belongs here too.
static func _state(labels: Array, camera: Camera3D, covered: Array[Rect2], room: Rect2) -> Array:
	var state := [camera.global_transform, camera.fov, camera.get_viewport().get_visible_rect(), covered.duplicate(), room]
	for label: MapLabel in labels:
		if label.is_visible_in_tree():
			state.append_array([label.get_instance_id(), label.text, label.global_position, label.home, label.pixel_size,
					label.gives_way, label.short_reach, label.may_go, label.offset, label.layers])
	return state


static func _find_places(labels: Array, camera: Camera3D, covered: Array[Rect2], room: Rect2) -> void:
	if _moves.is_empty():
		_moves = _all_moves()
	var taken := covered.duplicate()
	var screen := camera.get_viewport().get_visible_rect()
	if not room.has_area():
		room = screen
	for label: MapLabel in labels:
		if not label.is_visible_in_tree() or label.text.is_empty():
			continue
		var zoom := label._screen_units(camera)
		var size := label.font_size_on_map() * zoom
		var line := size.y / (label.text.count("\n") + 1)
		var place := camera.unproject_position(label.global_position)
		var at := place + Vector2(label.home.x, -label.home.y) * zoom
		var in_view := screen.has_point(place)
		if in_view:
			# The sides of the screen must not cut the words of something in view.
			at.x = clampf(at.x, room.position.x + size.x / 2.0, maxf(room.end.x, room.position.x + size.x) - size.x / 2.0)
		var home_rect := Rect2(at - size / 2.0, size)
		var reach := label.short_reach if label.gives_way else REACH
		if label.hides_others or (not label.gives_way
				and covered.any(func(part: Rect2) -> bool: return part.intersects(home_rect))):
			reach = REACH_FROM_UNDER
		var near := taken.filter(func(other: Rect2) -> bool: return other.intersects(home_rect.grow(reach * line)))
		var move := Vector2.ZERO
		var found := false
		for step in _moves:
			if step.length() > reach:
				break
			var rect := Rect2(home_rect.position + step * line, size)
			if in_view and not room.encloses(rect):
				continue
			found = true
			for other: Rect2 in near:
				if other.intersects(rect):
					found = false
					break
			if found:
				move = step * line
				taken.append(rect)
				break
		if not found and in_view and label.may_go and not label.gives_way:
			# It may just fit between two others, where whole steps go past the gap.
			var gap := _gap_beside(home_rect, near, room, reach * line)
			if gap.has_area():
				found = true
				move = gap.position - home_rect.position
				taken.append(gap)
		if not found and in_view and not (label.gives_way or label.may_go) and covered.any(
				func(part: Rect2) -> bool: return part.intersects(home_rect)):
			# Words that must be read go further rather than stay under a panel.
			var place_left := _nearest_free(home_rect, taken, room.intersection(home_rect.grow(REACH_FROM_UNDER * line)), line / 2.0)
			if place_left.has_area():
				found = true
				move = place_left.position - home_rect.position
				taken.append(place_left)
		if not found and not (label.gives_way or label.may_go):
			# It covers others where it is, and the rest should not join them.
			taken.append(home_rect)
		# Set once, because each change draws the words anew.
		var from_place := (at + move - place) / zoom
		label.offset = Vector2(from_place.x, -from_place.y)
		label.layers = 1 if found or not (label.gives_way or label.may_go) else 0


## The nearest free place straight above or below `home` that touches one of the `near` ones, or nothing.
static func _gap_beside(home: Rect2, near: Array[Rect2], room: Rect2, reach: float) -> Rect2:
	var best := Rect2()
	var least := reach
	for other in near:
		for y: float in [other.end.y, other.position.y - home.size.y]:
			var rect := Rect2(Vector2(home.position.x, y), home.size)
			if absf(y - home.position.y) <= least and room.encloses(rect) and not near.any(
					func(part: Rect2) -> bool: return part.intersects(rect)):
				least = absf(y - home.position.y)
				best = rect
	return best


## The free place in `room` that is nearest to `home`, or nothing.
static func _nearest_free(home: Rect2, taken: Array[Rect2], room: Rect2, step: float) -> Rect2:
	var best := Rect2()
	var least := INF
	var y := room.position.y
	while y + home.size.y <= room.end.y:
		var x := room.position.x
		while x + home.size.x <= room.end.x:
			var rect := Rect2(Vector2(x, y), home.size)
			var away := rect.position.distance_squared_to(home.position)
			if away < least and not taken.any(func(other: Rect2) -> bool: return other.intersects(rect)):
				least = away
				best = rect
			x += step
		y += step
	return best


## Every way a label may move, in lines, the shortest first. Far ones go only up or down.
static func _all_moves() -> Array[Vector2]:
	var moves: Array[Vector2] = []
	for half in range(-14, 15):
		for side in range(-3, 4):
			var move := Vector2(side, half / 2.0)
			if side == 0 or move.length() <= REACH:
				moves.append(move)
	moves.sort_custom(func(a: Vector2, b: Vector2) -> bool:
		return a.length_squared() < b.length_squared() if a.length_squared() != b.length_squared() else a > b)
	return moves


## Moves this label up by whole lines until it covers none of the others.
func stack_on(others: Array, camera: Camera3D) -> void:
	for line in STACK:
		var rect := _rect_on_screen(camera)
		if not others.any(func(other: MapLabel) -> bool: return other.layers != 0 and other._rect_on_screen(camera).intersects(rect)):
			return
		home.y += font_size_on_map().y


func _rect_on_screen(camera: Camera3D) -> Rect2:
	var zoom := _screen_units(camera)
	var size := font_size_on_map() * zoom
	return Rect2(camera.unproject_position(global_position) + Vector2(offset.x, -offset.y) * zoom - size / 2.0, size)


## The size of its text, in the label's own pixels.
func font_size_on_map() -> Vector2:
	if _measured != text:
		_measured = text
		var drawn_with := font if font != null else ThemeDB.get_project_theme().default_font
		_size = drawn_with.get_multiline_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size)
	return _size


## How large one of the label's own pixels is on the screen, in layout units.
func _screen_units(camera: Camera3D) -> float:
	return pixel_size * get_viewport().get_visible_rect().size.y / (2.0 * tan(deg_to_rad(camera.fov) / 2.0))


## Draws it over every other label, also over badges.
func put_on_top() -> void:
	render_priority = 4
	outline_render_priority = 3


## `behind` puts it under labels that matter more where they overlap.
func _init(words: String, height: float, behind := false) -> void:
	render_priority = 0 if behind else 2
	outline_render_priority = render_priority - 1
	text = words
	position.y = height
	billboard = BaseMaterial3D.BILLBOARD_ENABLED
	no_depth_test = true
	fixed_size = true
	font_size = 32
	outline_size = 10
	modulate = Palette.HULL_LIGHT
	outline_modulate = Palette.ASH_DARK


func _ready() -> void:
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	fit_text()


func fit_text() -> void:
	pixel_size = SCALE * TextSize.factor / get_viewport().get_visible_rect().size.y
