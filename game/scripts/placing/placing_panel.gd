class_name PlacingPanel
extends WrapRow
## A row above the orders with words and buttons for putting things on the map. On a phone it
## takes the place of the crews and of New shield while it is open.

## Of the words, in layout units at the normal text size.
const WIDTH := 196.0

@onready var _words: Label = %PlacingWords
@onready var _words_panel: PanelContainer = %WordsPanel

var _width := WIDTH


func _ready() -> void:
	super()
	add_to_group(TextSize.GROUP)
	get_viewport().size_changed.connect(fit_text)
	visibility_changed.connect(_make_room)
	fit_text()


func fit_text() -> void:
	var room := SafeArea.room(self).x - _words_panel.get_theme_stylebox(&"panel").get_minimum_size().x
	_words.custom_minimum_size.x = minf(_width * TextSize.factor, room)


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


## One panel can open as another closes, in any order.
func _make_room() -> void:
	var orders := get_parent() as OrderBar
	if orders != null:
		orders.makes_room = orders.get_children().any(func(part: Node) -> bool: return part is PlacingPanel and part.visible)
