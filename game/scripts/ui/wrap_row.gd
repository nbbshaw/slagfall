class_name WrapRow
extends HFlowContainer
## A row that stays in one line while the screen is wide enough, and wraps when it is not.


func _ready() -> void:
	get_viewport().size_changed.connect(fit)
	child_entered_tree.connect(_watch)
	child_exiting_tree.connect(func(_child: Node) -> void: fit.call_deferred())
	for child in get_children():
		_watch(child)
	fit()


## Buttons in a single line are as high as the row, as in any other row, unless they ask to stay
## at its top.
func _notification(what: int) -> void:
	if what == NOTIFICATION_SORT_CHILDREN and get_line_count() == 1:
		for child in get_children():
			if child is Control and child.visible and child.size_flags_vertical != Control.SIZE_SHRINK_BEGIN:
				# A row that fills from below puts them at its bottom.
				child.position.y = 0.0
				child.size.y = size.y


func _watch(child: Node) -> void:
	if child is Control and not child.minimum_size_changed.is_connected(fit):
		child.minimum_size_changed.connect(fit)
		child.visibility_changed.connect(fit)
		fit.call_deferred()


## Call it when its parts change while it may be hidden, because they do not tell then.
func fit() -> void:
	if not is_inside_tree():
		return
	var width := 0.0
	var count := 0
	for child in get_children():
		if child is Control and child.visible:
			width += child.get_combined_minimum_size().x
			count += 1
	width += get_theme_constant(&"h_separation") * maxi(count - 1, 0)
	custom_minimum_size.x = minf(width, SafeArea.room(self).x)
