class_name PlacingPanel
extends WrapRow
## A row above the orders with words and buttons for putting things on the map. On a phone it
## takes the place of the crews and of New shield while it is open.

## Of the words, in layout units at the normal text size.
const WIDTH := 196.0
## The least of one line beside the buttons.
const LEAST_LINE := 120.0

@onready var _words: Label = %PlacingWords
@onready var _words_panel: PanelContainer = %WordsPanel

## Whether it is open without the player having asked for it. Then the crews on a phone stay.
var leaves_crews := false:
	set(on):
		if leaves_crews != on:
			# The bar looks at this whenever the panel opens.
			hide()
			leaves_crews = on

var _width := WIDTH
## Whether the words are about a place, and the player may want to tap another one.
var _wants_map := false:
	set(on):
		if _wants_map != on:
			_wants_map = on
			fit_text()
## The player asked for the rest of words that were cut short.
var _opened := false


func _ready() -> void:
	super()
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	_words_panel.gui_input.connect(_on_words_touched)
	visibility_changed.connect(func() -> void: _opened = false)
	fit_text()


func fit_text() -> void:
	var margins := _words_panel.get_theme_stylebox(&"panel").get_minimum_size().x
	var room := SafeArea.room(self).x - margins
	var is_short := _is_short()
	_words.custom_minimum_size.x = minf(_width * TextSize.factor, room)
	var is_cut := is_short and not _opened
	_words.max_lines_visible = 1 if is_cut else -1
	_words.text_overrun_behavior = TextServer.OVERRUN_TRIM_WORD_ELLIPSIS if is_cut else TextServer.OVERRUN_NO_TRIMMING
	# The map behind other words is never what a tap on them means.
	_words_panel.mouse_filter = MOUSE_FILTER_IGNORE if _wants_map and not is_short else MOUSE_FILTER_PASS
	if is_short:
		# One line beside the buttons, if it is long enough there to say anything.
		for button: Node in get_children():
			if button is Button and button.visible:
				room -= button.get_combined_minimum_size().x + get_theme_constant(&"h_separation")
		var is_beside := room >= LEAST_LINE * TextSize.factor
		_words.custom_minimum_size.x = floorf(room) if is_beside else SafeArea.room(self).x - margins
		if is_cut and not is_beside:
			# Upright there is more height than width.
			_words.max_lines_visible = 2


## Large text on a small phone would leave no map to tap. Then the words about a place are one line,
## or two upright, and a tap on them shows the rest.
func _is_short() -> bool:
	var screen := SafeArea.room(self)
	return _wants_map and TextSize.factor >= OrderBar.LARGE_TEXT and minf(screen.x, screen.y) < OrderBar.SMALL_SCREEN


func _on_words_touched(event: InputEvent) -> void:
	if not _row_scrolls():
		_words_panel.accept_event()
	if _is_short() and event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and not event.pressed:
		_opened = not _opened
		fit_text()


## Whether the row around this has more than it shows. Then it needs the finger, and stops taps itself.
func _row_scrolls() -> bool:
	var parent := get_parent()
	while parent != null and parent is not FitScroll:
		parent = parent.get_parent()
	return parent != null and (parent as FitScroll).get_v_scroll_bar().max_value > (parent as FitScroll).get_v_scroll_bar().page


## Says something about a place on the map.
func _say_place(words: String, width := WIDTH) -> void:
	_wants_map = true
	_set_words(words, width)
	fit_text()


## Says something that has nothing to do with a place.
func _say(words: String, width := WIDTH) -> void:
	_wants_map = false
	_set_words(words, width)


## Set only when they change, or a screen reader would say them again.
func _set_words(words: String, width: float) -> void:
	if _width != width:
		_width = width
		fit_text()
	if _words.text != words:
		_words.text = words


## With large text, the orders scroll. Then this must not open out of sight.
func _appear() -> void:
	if visible:
		return
	show()
	_scroll_into_view()


func _scroll_into_view() -> void:
	var parent := get_parent()
	while parent != null:
		if parent is FitScroll:
			parent.reveal(self)
			return
		parent = parent.get_parent()

