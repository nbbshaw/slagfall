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

## Words that stay at the top once they have scrolled out of view, the most important first, such
## as a clock.
var headings: Array[Label] = []
## Gives a short form of the first of them, for when the row is too low for all its words.
var short_heading := Callable()
## Whether the short form may cover the whole row where there is no room for both, for example
## while the clock counts down to danger.
var heading_first := false

var _shown: Control
var _pinned := PanelContainer.new()
var _pinned_words := Label.new()
var _style: StyleBox
var _low_style: StyleBox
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
	_style = get_theme_stylebox(&"panel", &"PanelContainer")
	_low_style = _style.duplicate()
	_low_style.content_margin_top = 0.0
	_low_style.content_margin_bottom = 0.0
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


## Moves by a share of what shows, down when `pages` is above 0.
func scroll_by(pages: float) -> void:
	# The player decides now, and not what is still being revealed.
	set_process(false)
	var page := size.y - heading_height(scroll_vertical)
	scroll_vertical += int(page * pages)


func _process(_delta: float) -> void:
	_frames_left -= 1
	if _frames_left <= 0 or not is_instance_valid(_shown):
		set_process(false)
		return
	if not _shown.is_visible_in_tree():
		scroll_vertical = 0
		return
	var at := _top_of(_shown)
	# The heading lies over what is at the top.
	if at > 0.0:
		at -= heading_height(at)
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


## How much of the top the headings take while they are pinned there, with the gap below them, once
## the row has scrolled to `scroll`. 0 if there is none, or no room for a finger's width of
## something else.
func heading_height(scroll := INF) -> float:
	var height := _fit_heading(scroll)
	# That was only a question. What shows stays as it was.
	if _pinned.visible:
		show_heading()
	return height


func _fit_heading(scroll: float) -> float:
	if headings.is_empty() or not headings[0].visible or not _bar.visible:
		return 0.0
	var height := _pin(_words_at(scroll))
	if height > size.y - LEAST_BESIDE_HEADING:
		height = _pin(headings[0].text)
	if height > size.y - LEAST_BESIDE_HEADING and short_heading.is_valid():
		height = _pin(short_heading.call(), true)
	return height if height <= size.y - LEAST_BESIDE_HEADING else 0.0


## The headings that are out of view, or that the ones before them hide.
func _words_at(scroll: float) -> String:
	var words := headings[0].text
	var hidden := _pin(words)
	var room := size.x - _pinned.get_theme_stylebox(&"panel").get_minimum_size().x
	for more: Label in headings.slice(1):
		if more.is_visible_in_tree() and _top_of(more) < scroll + hidden:
			var beside := words + "   " + more.text
			var font := _pinned_words.get_theme_font(&"font")
			var width := font.get_string_size(beside, HORIZONTAL_ALIGNMENT_LEFT, -1, _pinned_words.get_theme_font_size(&"font_size")).x
			words = beside if width <= room else words + "\n" + more.text
	return words


## Puts words into the pinned heading. Returns how high it is then, with the gap below it. `low`
## leaves out the space above and below the words.
func _pin(words: String, low := false) -> float:
	_pinned_words.text = words
	var colour := headings[0].get_theme_color(&"font_color")
	if _pinned_words.get_theme_color(&"font_color") != colour:
		_pinned_words.add_theme_color_override(&"font_color", colour)
	var style := _low_style if low else _style
	if _pinned.get_theme_stylebox(&"panel") != style:
		_pinned.add_theme_stylebox_override(&"panel", style)
	var edges := style.get_minimum_size()
	TextSize.wrap(_pinned_words, size.x - edges.x)
	# A label tells how many lines it takes only once it has its width.
	_pinned_words.size.x = size.x - edges.x
	var spacing := _pinned_words.get_theme_constant(&"line_spacing")
	var lines := _pinned_words.get_line_count()
	_pinned.size = Vector2(size.x, lines * (_pinned_words.get_line_height() + spacing) - spacing + edges.y)
	return _pinned.size.y + GAP


## Where a heading is in the whole row. Not where it is on the screen, because that changes only
## after the scrolling.
func _top_of(part: Control) -> float:
	return part.global_position.y - _held.global_position.y


## Call it when the headings' words change.
func show_heading() -> void:
	if headings.is_empty() or not is_inside_tree():
		return
	var at := _top_of(headings[0])
	var gone := at < scroll_vertical - GAP
	var cut := at + headings[0].size.y > scroll_vertical + size.y
	var shown := gone and _fit_heading(scroll_vertical) > 0.0
	if not shown and _bar.visible and short_heading.is_valid() and (heading_first if gone else cut):
		_pin(short_heading.call(), true)
		shown = _pinned_words.get_line_count() == 1
		# What it covers comes back once there is room again, such as after a message.
		_pinned.size.y = maxf(_pinned.size.y, size.y)
	_pinned.visible = shown and headings[0].visible and is_visible_in_tree()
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


## Lets a finger that starts on a button in `holder`, or on that button itself, scroll the page
## around it. A press that turns into scrolling does not count as one.
static func let_buttons_scroll(holder: Node) -> void:
	for button: Node in holder.find_children("*", "Button", true, false) + [holder]:
		if button is Button:
			button.mouse_filter = MOUSE_FILTER_PASS


func _place_bar() -> void:
	_bar.size = Vector2(_bar.get_combined_minimum_size().x, size.y)
	_bar.global_position = get_global_rect().position + Vector2(size.x + (SafeArea.GAP - _bar.size.x) / 2, 0)


## Touches beside the panels reach the map, also while this scrolls.
func _has_point(point: Vector2) -> bool:
	if not Rect2(Vector2.ZERO, size).has_point(point):
		return false
	var at := global_position + point
	return _held.get_children().any(func(part: Node) -> bool: return _is_at(part, at))


## Rows that only hold buttons do not count themselves, because the map shows between those.
func _is_at(part: Node, at: Vector2) -> bool:
	if not (part is Control and part.visible and part.get_global_rect().has_point(at)):
		return false
	if part is FlowContainer and part.mouse_filter == MOUSE_FILTER_IGNORE:
		return part.get_children().any(func(inner: Node) -> bool: return _is_at(inner, at))
	return true
