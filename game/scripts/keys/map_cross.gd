class_name MapCross
extends Control
## Marks the middle of the view for players who choose places on the map with a key.
## Hidden until that key is used, and again after a click or a touch.

const ARM := 14.0
const GAP := 5.0


func _ready() -> void:
	hide()


func _input(event: InputEvent) -> void:
	if event is InputEventMouseButton or event is InputEventScreenTouch:
		hide()


func _draw() -> void:
	for line: Array in [[Palette.ASH_DARK, 6.0, 1.0], [Palette.HULL_LIGHT, 2.0, 0.0]]:
		for side: Vector2 in [Vector2.LEFT, Vector2.RIGHT, Vector2.UP, Vector2.DOWN]:
			draw_line(size / 2.0 + side * (GAP - line[2]), size / 2.0 + side * (ARM + line[2]), line[0], line[1])
