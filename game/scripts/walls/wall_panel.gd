class_name WallPanel
extends PlacingPanel
## Says what a wall on a side of the pad would do, with the button that sends a crew there.

signal raise_pressed

## Of the words on a phone held sideways, which has more width than height to spare.
const WIDE := 400.0

@onready var _raise: Button = %RaiseWall


func _ready() -> void:
	super()
	_raise.pressed.connect(raise_pressed.emit)


## `price` is empty where nothing can be raised. `traps` asks on the button itself, because the crew will then not stop at the limit.
func show_side(words: String, price := "", traps := false) -> void:
	var low := get_viewport_rect().size.y < StatusPanel.LOW_SCREEN
	_raise.text = tr("walls.raise_anyway" if traps else "walls.raise") + ("" if price.is_empty() else (": " if low else "\n") + price)
	_raise.disabled = price.is_empty()
	_say_place(words, WIDE if low else WIDTH)
	_appear()
