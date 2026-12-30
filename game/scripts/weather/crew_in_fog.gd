class_name CrewInFog
extends Node3D
## How many seconds a crew can stay out in the fog, over the badge with its number.

## Times in the list are rounded to this, so that a screen reader does not say them every second.
const ROUND_TO := 5
## How far over the crew's badge, in the label's own pixels.
const OVER_BADGE := CrewShape.ABOVE + Vector2(0.0, CrewBadge.SIZE.y)

var id := 0
var seconds := 0
var label := MapLabel.new("", CrewShape.NUMBER_HEIGHT)

var _from := Vector3.ZERO
var _to := Vector3.ZERO
var _step := -1


func _init(crew: Dictionary) -> void:
	id = crew.id
	_from = Ground.to_world(crew.x, crew.y)
	_to = _from
	label.modulate = Palette.shown(Palette.DANGER)
	label.home = OVER_BADGE
	# It matters as much as the badge, so it may go as far to find a free place.
	label.hides_others = true
	add_child(label)


## Takes in a new snapshot. The same step comes twice when an order is given while paused.
func update(crew: Dictionary, step: int, seconds_left: int) -> void:
	seconds = seconds_left
	# With the crew's number, because other words may push it away from the crew.
	label.text = tr("weather.seconds").format({"crew": id, "seconds": seconds})
	if step != _step:
		_from = _to
	_step = step
	_to = Ground.to_world(crew.x, crew.y)
	if _from.distance_to(_to) > CrewShape.JUMP:
		_from = _to


func draw(part_step: float) -> void:
	position = _from.lerp(_to, part_step)


## Never more than is left, apart from the last few seconds.
func rounded_seconds() -> int:
	return maxi(seconds / ROUND_TO * ROUND_TO, ROUND_TO)
