class_name BeaconPanel
extends PlacingPanel
## Says what the slag beacon would do at a place, with the button that puts it there.

signal place_pressed

## The width of the words, so that a small phone held sideways has room for the whole row.
const NARROW := 156.0

@onready var _place: Button = %PlaceBeacon


func _ready() -> void:
	super()
	_place.pressed.connect(place_pressed.emit)


## The button is greyed out where the beacon cannot go. `moves` is for one that stands already.
func show_place(words: String, allowed: bool, moves: bool) -> void:
	_place.text = tr("beacon.move_here" if moves else "beacon.place_here")
	_place.disabled = not allowed
	_say_place(words, NARROW)
	_appear()
