class_name MemorialPanel
extends PlacingPanel
## Says whom a memorial is for and whether it may stand at a place, with the button for that.

signal place_pressed

@onready var _place: Button = %PlaceMemorial


func _ready() -> void:
	super()
	_place.pressed.connect(place_pressed.emit)


func show_place(words: String, allowed: bool) -> void:
	_place.disabled = not allowed
	_say_place(words)
	_appear()
