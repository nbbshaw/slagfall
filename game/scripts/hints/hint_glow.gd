class_name HintGlow
extends Control
## A bright frame on a button. It slowly grows thicker and thinner, or stays still for players
## who want less movement. Its brightness never changes, so it is no flash.

const THICKNESS := 4.0
const SWING := 1.5
const SWINGS_PER_SECOND := 0.7

## Tells a screen reader that the button can be paid for now.
var tells_price := false

var _time := 0.0


func _ready() -> void:
	mouse_filter = MOUSE_FILTER_IGNORE
	set_anchors_and_offsets_preset(PRESET_FULL_RECT)
	if tells_price:
		(get_parent() as Control).accessibility_description = tr("hints.affordable")


func _process(delta: float) -> void:
	_time += delta
	if not Motion.reduced:
		queue_redraw()


func _draw() -> void:
	var swing := 0.0 if Motion.reduced else sin(_time * TAU * SWINGS_PER_SECOND) * SWING
	var width := THICKNESS + swing
	draw_rect(Rect2(Vector2.ZERO, size).grow(-width / 2.0), Palette.LAMP, false, width)


func leave() -> void:
	(get_parent() as Control).accessibility_description = ""
	queue_free()
