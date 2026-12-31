class_name FitScroll
extends ScrollContainer
## Is as tall as what it holds, up to a limit, and scrolls beyond that. While everything
## fits it does nothing, and touches beside the buttons still reach the map.

## Containers need a few frames to give a new part its place.
const SETTLE_FRAMES := 8
## Between a pinned heading and what it lies above.
const GAP := 4.0
## A heading is pinned only where this much of the rest still shows.
const LEAST_BESIDE_HEADING := 48.0

## The most of the screen's height it may take, from 0 to 1.
@export_range(0.0, 1.0) var share := 0.35

## The most height it may take, in layout units. Replaces `share` when it is above 0.
var limit := 0.0:
	set(value):
		if not is_equal_approx(limit, value):
			limit = value
			fit()

## Words that stay at the top once they have scrolled out of view, such as a clock.
var heading: Label:
	set(value):
		heading = value
		show_heading()

var _shown: Control
var _pinned := PanelContainer.new()
var _pinned_words := Label.new()
## Stands beside the panels, in the safe area's margin. The usual bar takes width from them,
## which can wrap a line and so make them need the bar.
var _bar := VScrollBar.new()
var _frames_left := 0
## The finger that went down on the pinned heading, its height there, and the scrolling then.
var _finger := -1
var _finger_from := 0.0
var _scroll_from := 0

@onready var _held: Control = get_child(0)


func _ready() -> void:
	horizontal_scroll_mode = SCROLL_MODE_DISABLED
	vertical_scroll_mode = SCROLL_MODE_SHOW_NEVER
	follow_focus = true
	_bar.top_level = true
	_bar.hide()
	add_child(_bar, false, INTERNAL_MODE_BACK)
	get_v_scroll_bar().share(_bar)
	_pinned.top_level = true
	# It keeps touches from the map and from buttons behind it. Godot passes none on from a
	# top level part to this row, so the row follows such a finger itself.
	_pinned.mouse_filter = MOUSE_FILTER_STOP
	_pinned.gui_input.connect(_on_pinned_input)
	set_process_input(false)
	# Other words scroll behind it, and must not show through.
	var solid: StyleBoxFlat = get_theme_stylebox(&"panel", &"PanelContainer").duplicate()
	solid.bg_color.a = 1.0
	_pinned.add_theme_stylebox_override(&"panel", solid)
	_pinned.hide()
	_pinned.add_child(_pinned_words)
	add_child(_pinned, false, INTERNAL_MODE_BACK)
	_bar.value_changed.connect(func(_value: float) -> void: show_heading())
	item_rect_changed.connect(show_heading)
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
	if not _shown.is_visible_in_tree():
		scroll_vertical = 0
		return
	var at := _shown.global_position.y - _held.global_position.y
	# The heading lies over what is at the top.
	if at > 0.0:
		at -= heading_height()
	scroll_vertical = int(at)


func _on_pinned_input(event: InputEvent) -> void:
	_pinned.accept_event()
	if event is InputEventScreenTouch and event.pressed and _finger < 0:
		_finger = event.index
		_finger_from = _pinned.global_position.y + event.position.y
		_scroll_from = scroll_vertical
		set_process_input(true)
	elif event is InputEventMouseButton and event.pressed:
		var step := int(size.y / 8.0 * event.factor)
		if event.button_index == MOUSE_BUTTON_WHEEL_UP:
			scroll_vertical -= step
		elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			scroll_vertical += step


## Follows the finger to its end, because the pinned heading goes once the real one is back.
func _input(event: InputEvent) -> void:
	if event is InputEventScreenDrag and event.index == _finger:
		scroll_vertical = _scroll_from + int(_finger_from - event.position.y)
	elif event is InputEventScreenTouch and event.index == _finger and not event.pressed:
		_finger = -1
		set_process_input(false)


## How much of the top the heading takes while it is pinned there, with the gap below it. 0 if
## there is none, or no room for it and a finger's width of something else.
func heading_height() -> float:
	if heading == null or not heading.visible or not _bar.visible:
		return 0.0
	_pinned_words.text = heading.text
	var colour := heading.get_theme_color(&"font_color")
	if _pinned_words.get_theme_color(&"font_color") != colour:
		_pinned_words.add_theme_color_override(&"font_color", colour)
	var edges := _pinned.get_theme_stylebox(&"panel").get_minimum_size()
	TextSize.wrap(_pinned_words, size.x - edges.x)
	# A label tells how many lines it takes only once it has its width.
	_pinned_words.size.x = size.x - edges.x
	var spacing := _pinned_words.get_theme_constant(&"line_spacing")
	var lines := _pinned_words.get_line_count()
	_pinned.size = Vector2(size.x, lines * (_pinned_words.get_line_height() + spacing) - spacing + edges.y)
	var height := _pinned.size.y + GAP
	return height if height + LEAST_BESIDE_HEADING <= size.y else 0.0


## Call it when the heading's words change.
func show_heading() -> void:
	if heading == null or not is_inside_tree():
		return
	# Not where it is on the screen, because that changes only after the scrolling.
	var gone := heading.global_position.y - _held.global_position.y < scroll_vertical - GAP
	_pinned.visible = gone and is_visible_in_tree() and heading_height() > 0.0
	if _pinned.visible:
		_pinned.global_position = global_position


## Where the pinned heading hides the map, or nothing.
func pinned_part() -> Rect2:
	return _pinned.get_global_rect() if _pinned.is_visible_in_tree() else Rect2()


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
