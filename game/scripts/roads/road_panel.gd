class_name RoadPanel
extends PlacingPanel
## Says where a new road goes or how wide a gap is, with the button to lay or mend it.

signal lay_pressed
signal mend_pressed

## Of the words on a phone held sideways, which has more width than height to spare.
const WIDE := 300.0

@onready var _lay: Button = %LayRoad
@onready var _mend: Button = %MendRoad


func _ready() -> void:
	super()
	_lay.pressed.connect(lay_pressed.emit)
	_mend.pressed.connect(mend_pressed.emit)


## `metal` is the price, or 0 before there is a way.
func show_plan(words: String, metal: int, allowed: bool) -> void:
	_lay.show()
	_mend.hide()
	var lay := tr("roads.lay")
	_lay.text = lay if metal == 0 else lay + (": " if _is_low() else "\n") + tr("roads.price").format({"metal": metal})
	_lay.disabled = not allowed
	_say_place(words, WIDE if _is_low() else WIDTH)
	_appear()


func show_gap(words: String) -> void:
	_lay.hide()
	_mend.show()
	_wants_map = false
	_say(words, WIDE if _is_low() else WIDTH)
	_appear()


## With large text, words as wide as that would push the button to a line that is out of sight.
func _is_low() -> bool:
	return get_viewport_rect().size.y < StatusPanel.LOW_SCREEN and TextSize.factor < 1.5
