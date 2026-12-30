class_name CentredColumn
extends Control
## Keeps its one child in the middle, and no wider than is easy to read.

const WIDEST := 640.0


func _ready() -> void:
	resized.connect(_fit)
	# Text needs less height once it has its full width.
	(get_child(0) as Control).minimum_size_changed.connect(_fit)
	_fit()


func _fit() -> void:
	var width := minf(size.x, WIDEST)
	var child: Control = get_child(0)
	child.position = Vector2((size.x - width) / 2.0, 0.0)
	child.size = Vector2(width, size.y)
