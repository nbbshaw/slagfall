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
	_words_panel.mouse_filter = MOUSE_FILTER_STOP if is_short else MOUSE_FILTER_IGNORE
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
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT and not event.pressed:
		_opened = not _opened
		fit_text()


## Says something about a place on the map.
func _say_place(words: String, width := WIDTH) -> void:
	_wants_map = true
	_say(words, width)
	fit_text()


## Set only when they change, or a screen reader would say them again.
func _say(words: String, width := WIDTH) -> void:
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
	var parent := get_parent()
	while parent != null:
		if parent is FitScroll:
			parent.reveal(self)
			return
		parent = parent.get_parent()

