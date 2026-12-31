class_name FitScroll
extends ScrollContainer
## Is as tall as what it holds, up to a limit, and scrolls beyond that. While everything
## fits it does nothing, and touches beside the buttons still reach the map.

## Containers need a few frames to give a new part its place.
const SETTLE_FRAMES := 8

## The most of the screen's height it may take, from 0 to 1.
@export_range(0.0, 1.0) var share := 0.35

## The most height it may take, in layout units. Replaces `share` when it is above 0.
var limit := 0.0:
	set(value):
		if not is_equal_approx(limit, value):
			limit = value
			fit()

var _shown: Control
## Stands beside the panels, in the safe area's margin. The usual bar takes width from them,
## which can wrap a line and so make them need the bar.
var _bar := VScrollBar.new()
var _frames_left := 0

@onready var _held: Control = get_child(0)


func _ready() -> void:
	horizontal_scroll_mode = SCROLL_MODE_DISABLED
	vertical_scroll_mode = SCROLL_MODE_SHOW_NEVER
	follow_focus = true
	_bar.top_level = true
	_bar.hide()
	add_child(_bar, false, INTERNAL_MODE_BACK)
	get_v_scroll_bar().share(_bar)
	item_rect_changed.connect(_place_bar)
	# A finger may slip this far and still press a button.
	scroll_deadzone = 12
	get_viewport().size_changed.connect(fit)
	_held.minimum_size_changed.connect(fit)
	_held.visibility_changed.connect(fit)
	set_process(false)
	fit()


## Scrolls to a part of what it holds, or back to the start if that part is hidden.
func reveal(part: Control) -> void:
	_shown = part
	_frames_left = SETTLE_FRAMES
	set_process(true)


func _process(_delta: float) -> void:
	_frames_left -= 1
	if _frames_left <= 0 or not is_instance_valid(_shown):
		set_process(false)
		return
	scroll_vertical = int(_shown.global_position.y - _held.global_position.y) if _shown.is_visible_in_tree() else 0


func fit() -> void:
	if not is_inside_tree() or _held == null:
		return
	visible = _held.visible
	var wanted := _held.get_combined_minimum_size().y
	var most := limit if limit > 0.0 else floorf(SafeArea.room(self).y * share)
	custom_minimum_size.y = minf(wanted, most)
	var scrolls := wanted > most
	_bar.visible = scrolls
	mouse_filter = MOUSE_FILTER_STOP if scrolls else MOUSE_FILTER_IGNORE
	# Lets a finger that starts on a button scroll too.
	for button: Button in _held.find_children("*", "Button", true, false):
		button.mouse_filter = MOUSE_FILTER_PASS if scrolls else MOUSE_FILTER_STOP
	# And one that starts on a panel. Panels that ignore touches keep doing so.
	for part in _held.get_children():
		if part is PanelContainer and part.mouse_filter != MOUSE_FILTER_IGNORE:
			part.mouse_filter = MOUSE_FILTER_PASS if scrolls else MOUSE_FILTER_STOP


func _place_bar() -> void:
	_bar.size = Vector2(_bar.get_combined_minimum_size().x, size.y)
	_bar.global_position = get_global_rect().position + Vector2(size.x + (SafeArea.GAP - _bar.size.x) / 2, 0)


## Touches beside the panels reach the map, also while this scrolls.
func _has_point(point: Vector2) -> bool:
	if not Rect2(Vector2.ZERO, size).has_point(point):
		return false
	var at := global_position + point
	return _held.get_children().any(func(part: Node) -> bool:
		return part is Control and part.visible and part.get_global_rect().has_point(at))
