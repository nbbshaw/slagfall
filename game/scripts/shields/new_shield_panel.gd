class_name NewShieldPanel
extends PlacingPanel
## Says what a new shield would cover at a place, with the button that builds it there.

signal build_pressed

## The width of the words on a phone held sideways, which has more width than height to spare.
const WIDE := 300.0

@onready var _build: Button = %BuildShieldHere


func _ready() -> void:
	super()
	_build.pressed.connect(build_pressed.emit)


## The button is greyed out until a place is chosen.
func show_place(words: String, chosen: bool) -> void:
	_say(words, WIDE if get_viewport_rect().size.y < StatusPanel.LOW_SCREEN else WIDTH)
	_build.disabled = not chosen
	_appear()
