class_name BeltPanel
extends PlacingPanel
## Says where a new belt goes or how a belt is, with the buttons to lay, mend or take it up.

signal lay_pressed
signal mend_pressed
signal take_up_pressed

## The width of the words beside two buttons, so that all three share a line on a phone.
const NARROW := 112.0
## Of the words on a phone held sideways, which has more width than height to spare.
const WIDE := 300.0

@onready var _lay: Button = %LayBelt
@onready var _mend: Button = %MendBelt
@onready var _take_up: Button = %TakeUpBelt


func _ready() -> void:
	super()
	_lay.pressed.connect(lay_pressed.emit)
	_mend.pressed.connect(mend_pressed.emit)
	_take_up.pressed.connect(take_up_pressed.emit)


## `metal` is the price, or 0 before there is a route. `moves` says that the belt lies there already.
func show_plan(words: String, metal: int, allowed: bool, moves := false) -> void:
	leaves_crews = false
	_show_only([_lay])
	var lay := tr("chains.move") if moves else tr("chains.lay")
	_lay.text = lay if metal == 0 else lay + (": " if _is_low() else "\n") + tr("chains.price").format({"metal": metal})
	_lay.disabled = not allowed
	_say_place(words, WIDE if _is_low() else WIDTH)
	_appear()


## `asks` changes Take up into its question.
func show_belt(belt: Dictionary, words: String, asks: bool) -> void:
	leaves_crews = false
	_show_only([_mend, _take_up])
	_wants_map = false
	_say(words, WIDE if _is_low() else NARROW)
	_mend.disabled = belt.cuts.is_empty()
	var question := tr("chains.take_up_for").format({"metal": belt.refund})
	# With room for the question from the start, the second press is where the first was.
	_take_up.custom_minimum_size.x = ceilf(TextSize.button_width(_take_up, question))
	_take_up.text = question if asks else tr("chains.take_up")
	_appear()


## Calls for a crew while nothing is chosen.
func show_cut(words: String) -> void:
	leaves_crews = true
	_show_only([_mend])
	_wants_map = false
	_say(words, WIDTH)
	_mend.disabled = false
	_appear()


func _show_only(parts: Array[Button]) -> void:
	for button: Button in [_lay, _mend, _take_up]:
		button.visible = button in parts


func _is_low() -> bool:
	return get_viewport_rect().size.y < StatusPanel.LOW_SCREEN
