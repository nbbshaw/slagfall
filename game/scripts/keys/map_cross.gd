class_name MapCross
extends Control
## Marks the place on the screen that a key chooses, for players who do not point at the map.
## It is in the middle, or as near to it as panels allow. Hidden until that key is used, and
## again after a click or a touch.

const ARM := 14.0
const GAP := 5.0
## Free space wanted around the cross, in layout units.
const CLEAR := 24.0
## How far apart the places are that it tries.
const STEP := 8.0

## Tells which parts of the screen panels cover. Set by whoever owns the cross.
var covered: Callable = func() -> Array[Rect2]: return []
## Where the cross is on the screen.
var spot := Vector2.ZERO

## The size of the screen and the covered parts when it last looked for a place.
var _placed_for := []


func _ready() -> void:
	hide()


# Panels come and go. The cross only moves when one would cover it, so that it stays on
# what the player put under it. Where every place is tight, looking again only helps once
# something has changed.
func _process(_delta: float) -> void:
	if not visible:
		return
	var parts: Array[Rect2] = covered.call()
	if _placed_for != [size, parts] and _room_at(spot, parts) < CLEAR:
		place()


func _input(event: InputEvent) -> void:
	if event is InputEventMouseButton or event is InputEventScreenTouch:
		hide()


## Finds the free place closest to the middle, or the one with most room if all are tight.
func place() -> void:
	var parts: Array[Rect2] = covered.call()
	_placed_for = [size, parts]
	var middle := size / 2.0
	var best := middle
	var best_room := _room_at(middle, parts)
	if best_room < CLEAR:
		for y in range(0, int(size.y), int(STEP)):
			for x in range(0, int(size.x), int(STEP)):
				var place := Vector2(x, y)
				var room := minf(_room_at(place, parts), CLEAR)
				if room > best_room or (room == best_room
						and place.distance_squared_to(middle) < best.distance_squared_to(middle)):
					best = place
					best_room = room
	if best != spot:
		spot = best
		queue_redraw()


func _draw() -> void:
	for line: Array in [[Palette.ASH_DARK, 6.0, 1.0], [Palette.HULL_LIGHT, 2.0, 0.0]]:
		for side: Vector2 in [Vector2.LEFT, Vector2.RIGHT, Vector2.UP, Vector2.DOWN]:
			draw_line(spot + side * (GAP - line[2]), spot + side * (ARM + line[2]), line[0], line[1])


## How far a place is from the nearest panel or edge of the screen. 0 under a panel.
func _room_at(place: Vector2, parts: Array[Rect2]) -> float:
	var room := minf(minf(place.x, size.x - place.x), minf(place.y, size.y - place.y))
	for part in parts:
		room = minf(room, place.distance_to(place.clamp(part.position, part.end)))
	return room
