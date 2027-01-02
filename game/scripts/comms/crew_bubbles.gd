class_name CrewBubbles
extends Control
## Short remarks of crews, each in a small plate over the one who speaks. They are side remarks,
## so a bubble goes away where it would cover something that a player needs. Lets touches through.
##
## Both are drawn here with plain boxes and one font, because a phone pays for every control.

const MOST := 2
## In layout units, at the normal text size.
const WIDTH := 200.0
const SMALL_WIDTH := 150.0
const MARGIN := Vector2(8.0, 4.0)
const GAP := 6.0
## The strip at the left of a plate, and the line from there to the crew's number.
const LINE := 2.0
## Where a plate may stand along a number, from one end to the other. The middle is best.
const SLIDES: Array[float] = [0.5, 0.25, 0.75, 0.0, 1.0]
const FADE := 0.4
const SHORTEST := 3.5
const LONGEST := 4.5
## From further away than this, in metres, nobody could tell who speaks.
const FURTHEST := 270.0

## Gives the crew's number on the map by its id, or null.
var badge_of := Callable()
## Gives the parts of the screen that no bubble may cover: panels, messages and buttons.
var covered := func() -> Array[Rect2]: return []
## Whether bubbles may show at all now, for example not while a place is being chosen.
var is_allowed := func() -> bool: return true
## Time stands still while the run does.
var is_paused := func() -> bool: return false
## Gives the distance of the camera in metres.
var distance := func() -> float: return 0.0

## The landing zones of the snapshot, in metres: from, to and how far slag may do harm.
var _zones: Array[Array] = []
var _bubbles: Array[Bubble] = []
var _drawn: Array = []


class Bubble:
	var id := ""
	var crew := 0
	var words := TextParagraph.new()
	var size := Vector2.ZERO
	var left := 0.0
	var at := Vector2.ZERO
	## Where the line to the crew ends.
	var foot := Vector2.ZERO
	## Which of the places beside the crew it has.
	var place := 0


func _ready() -> void:
	mouse_filter = MOUSE_FILTER_IGNORE
	# After the camera and the crews have moved.
	process_priority = 2


func _process(delta: float) -> void:
	if _bubbles.is_empty() or FrameSaver.saving:
		return
	if not is_paused.call():
		for bubble in _bubbles:
			bubble.left -= delta
	var stay: Array[Bubble] = []
	var parts: Array[Rect2] = covered.call()
	for bubble in _bubbles:
		if bubble.left > 0.0 and _find_place(bubble, parts, stay):
			stay.append(bubble)
	_bubbles = stay
	_draw_if_changed()


func show_zones(zones: Array) -> void:
	_zones.clear()
	for zone: Dictionary in zones:
		var from := Ground.to_world(zone.x, zone.y)
		var to := from
		if zone.get("drifts_to") != null:
			to = Ground.to_world(zone.drifts_to.x, zone.drifts_to.y)
		# Nobody can tell yet what a rough area will hurt, so only the area itself is drawn.
		var reach: int = zone.radius + (0 if zone.get("rough", false) else zone.blast_radius)
		_zones.append([from, to, reach / Ground.UNITS_PER_METRE])


## Whether this crew could say it now.
func has_room(crew: int, text: String) -> bool:
	var others := _bubbles.filter(func(bubble: Bubble) -> bool: return bubble.crew != crew)
	if others.size() >= MOST:
		return false
	return _find_place(_new_bubble("", crew, text), covered.call(), others, true)


## Shows it, in place of what this crew said before. Returns false if there is no room.
func say(id: String, crew: int, text: String) -> bool:
	if not has_room(crew, text):
		return false
	_bubbles = _bubbles.filter(func(bubble: Bubble) -> bool: return bubble.crew != crew)
	var bubble := _new_bubble(id, crew, text)
	_find_place(bubble, covered.call(), _bubbles, true)
	_bubbles.append(bubble)
	_draw_if_changed()
	return true


func clear() -> void:
	_bubbles.clear()
	_draw_if_changed()


## Where the bubbles are on the screen.
func places() -> Array[Rect2]:
	var found: Array[Rect2] = []
	for bubble in _bubbles:
		found.append(Rect2(bubble.at, bubble.size))
	return found


func _new_bubble(id: String, crew: int, text: String) -> Bubble:
	var bubble := Bubble.new()
	bubble.id = id
	bubble.crew = crew
	# Nobody has to read these, so they are small where there is little room for them.
	var is_small := minf(size.x, size.y) < OrderBar.SMALL_SCREEN
	var font_size := get_theme_font_size(&"font_size", &"SmallLabel" if is_small else &"Label")
	bubble.words.width = minf((SMALL_WIDTH if is_small else WIDTH) * TextSize.factor, size.x - 2.0 * MARGIN.x - LINE)
	bubble.words.add_string(text, get_theme_default_font(), font_size)
	bubble.size = (bubble.words.get_size() + 2.0 * MARGIN + Vector2(LINE, 0.0)).ceil()
	bubble.left = clampf(2.0 + text.length() / 16.0, SHORTEST, LONGEST)
	return bubble


## Puts the bubble at the first free place beside its crew. One that is already there stays as long
## as it can, so that it does not jump about. Returns false if it has to go.
func _find_place(bubble: Bubble, parts: Array[Rect2], others: Array, is_new := false) -> bool:
	var camera := get_viewport().get_camera_3d()
	var badge: MapLabel = badge_of.call(bubble.crew)
	if camera == null or badge == null or not badge.is_visible_in_tree() or not is_allowed.call() \
			or distance.call() > FURTHEST or camera.is_position_behind(badge.global_position):
		return false
	var number: Rect2 = badge._rect_on_screen(camera)
	var room := get_global_rect()
	if not room.encloses(number):
		return false
	var free := parts.duplicate()
	for other: Bubble in others:
		free.append(Rect2(other.at, other.size).grow(GAP))
	# What is only passing by may end up under a bubble, but no bubble starts on top of it.
	for label: MapLabel in get_tree().get_nodes_in_group(TextSize.GROUP).filter(func(part: Node) -> bool: return part is MapLabel):
		if label.layers != 0 and label.is_visible_in_tree() and not label.text.is_empty() \
				and (is_new or _is_steady(label)) and not camera.is_position_behind(label.global_position):
			free.append(label._rect_on_screen(camera))
	var places := _places_beside(number, bubble.size)
	for turn in places.size():
		var index := (bubble.place + turn) % places.size()
		var rect := Rect2(places[index], bubble.size)
		# It may slide along the edge of the screen, but not onto its own crew.
		rect.position = rect.position.clamp(room.position, room.end - bubble.size)
		if rect.intersects(number) or not room.encloses(rect) or free.any(rect.intersects) \
				or is_over_zone(rect):
			continue
		bubble.place = index
		bubble.at = rect.position.round()
		bubble.foot = number.get_center().clamp(rect.position, rect.end)
		bubble.foot = bubble.foot.clamp(number.position, number.end).round()
		return true
	return false


## Words that rise and go by themselves are not steady.
func _is_steady(label: MapLabel) -> bool:
	return not label.has_meta(&"at")


## From the best place to the last: above, beside, higher up, and below. Each can slide along the
## number, as long as the two still touch.
func _places_beside(number: Rect2, plate: Vector2) -> Array[Vector2]:
	var places: Array[Vector2] = []
	var least := number.position + number.size * 0.6 - plate
	var most := number.position + number.size * 0.4
	var above := number.position.y - plate.y - GAP
	var columns: Array[float] = []
	for share: float in SLIDES:
		columns.append(lerpf(least.x, most.x, share))
	for x in columns:
		places.append(Vector2(x, above))
	for share: float in SLIDES:
		var y := lerpf(least.y, most.y, share)
		places.append(Vector2(number.end.x + GAP, y))
		places.append(Vector2(number.position.x - plate.x - GAP, y))
	for y: float in [above - plate.y / 2.0, number.end.y + GAP]:
		for x in columns:
			places.append(Vector2(x, y))
	return places


## Whether this part of the screen lies over a landing area.
func is_over_zone(rect: Rect2) -> bool:
	var camera := get_viewport().get_camera_3d()
	return camera != null and _zones.any(_covers_zone.bind(rect, camera))


## Whether a part of the screen reaches into the place where slag may do harm. Seen from the camera,
## such a place is close to an ellipse.
func _covers_zone(zone: Array, rect: Rect2, camera: Camera3D) -> bool:
	for share: float in ([0.0] if zone[0] == zone[1] else [0.0, 0.25, 0.5, 0.75, 1.0]):
		var middle: Vector3 = zone[0].lerp(zone[1], share)
		if camera.is_position_behind(middle):
			continue
		var at := camera.unproject_position(middle)
		var wide := absf(camera.unproject_position(middle + Vector3.RIGHT * zone[2]).x - at.x)
		# The near half looks larger.
		var near: Vector3 = middle + Vector3.BACK * zone[2]
		var high := absf(camera.unproject_position(near).y - at.y) if not camera.is_position_behind(near) else INF
		var away := at.clamp(rect.position, rect.end) - at
		if away.x ** 2 / maxf(wide ** 2, 1.0) + away.y ** 2 / maxf(high ** 2, 1.0) <= 1.0:
			return true
	return false


func _draw_if_changed() -> void:
	var now: Array = [global_position]
	for bubble in _bubbles:
		now.append_array([bubble.id, bubble.crew, bubble.at, bubble.foot, _strength(bubble)])
	if now != _drawn:
		_drawn = now
		queue_redraw()


func _strength(bubble: Bubble) -> float:
	return 1.0 if Motion.reduced else snappedf(clampf(bubble.left / FADE, 0.0, 1.0), 0.1)


## All boxes before all words, so that each kind is drawn in one go.
func _draw() -> void:
	for bubble in _bubbles:
		var strength := _strength(bubble)
		var at := bubble.at - global_position
		var edge := Color(Palette.HULL_LIGHT, strength)
		_draw_line_to(bubble, edge)
		draw_rect(Rect2(at, bubble.size), Color(Palette.ASH_DARK, 0.92 * strength))
		draw_rect(Rect2(at, Vector2(LINE, bubble.size.y)), edge)
	for bubble in _bubbles:
		bubble.words.draw(get_canvas_item(), bubble.at - global_position + MARGIN + Vector2(LINE, 0.0),
				Color(Palette.HULL_LIGHT, _strength(bubble)))


func _draw_line_to(bubble: Bubble, colour: Color) -> void:
	var from := bubble.foot.clamp(bubble.at, bubble.at + bubble.size)
	var line := Rect2(from, Vector2.ZERO).expand(bubble.foot)
	line.position -= Vector2.ONE * LINE / 2.0
	line.size += Vector2.ONE * LINE
	line.position -= global_position
	draw_rect(line, colour)
