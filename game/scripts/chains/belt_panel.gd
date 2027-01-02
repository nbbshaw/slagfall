class_name BeltPanel
extends PlacingPanel
## Says where a new belt goes or how a belt is, with the buttons to lay, mend or take
## it up, or to let it come before the other belts of its building.

signal lay_pressed
signal mend_pressed
signal first_pressed
signal take_up_pressed

## The width of the words beside two buttons, so that all three share a line on a phone.
const NARROW := 112.0
## Of Mend and Fill first, as in the scene.
const LEAST_WIDTH := 72.0
## Of the words on a phone held sideways, which has more width than height to spare.
const WIDE := 300.0

## When Mend took the place of Fill first, so that a press meant for the one is not the other.
var _mend_came_at := -PlacingFeature.TOO_SOON

@onready var _lay: Button = %LayBelt
@onready var _mend: Button = %MendBelt
@onready var _first: Button = %FirstBelt
@onready var _take_up: Button = %TakeUpBelt


func _ready() -> void:
	super()
	_lay.pressed.connect(lay_pressed.emit)
	_mend.pressed.connect(func() -> void:
		if Time.get_ticks_msec() - _mend_came_at >= PlacingFeature.TOO_SOON:
			mend_pressed.emit())
	_first.pressed.connect(first_pressed.emit)
	_take_up.pressed.connect(take_up_pressed.emit)


## `metal` is the price, or 0 before there is a route. `does` is the text of the button.
func show_plan(words: String, metal: int, allowed: bool, does: String) -> void:
	leaves_crews = false
	_show_only([_lay])
	var lay := tr(does)
	_lay.text = lay if metal == 0 else lay + (": " if _is_low() else "\n") + tr("chains.price").format({"metal": metal})
	_lay.disabled = not allowed
	_say_place(words, WIDE if _is_low() else WIDTH)
	_appear()


## `asks` changes Take up into its question. `can_be_first` if the building has other belts too. A
## belt with a cut has to be mended first, so the two never need room at once.
func show_belt(belt: Dictionary, words: String, asks: bool, can_be_first: bool) -> void:
	leaves_crews = false
	if is_visible_in_tree() and _first.visible and not belt.cuts.is_empty():
		_mend_came_at = Time.get_ticks_msec()
	_show_only([_first if can_be_first and belt.cuts.is_empty() else _mend, _take_up])
	_first.text = tr("chains.share" if belt.get("first", false) else "chains.put_first")
	# With room for each of the words from the start, neither a press nor a cut moves a button.
	var widest := LEAST_WIDTH
	if can_be_first:
		for words_on_it in ["chains.share", "chains.put_first", "chains.mend"]:
			widest = maxf(widest, ceilf(TextSize.button_width(_first, tr(words_on_it))))
	_first.custom_minimum_size.x = widest
	_mend.custom_minimum_size.x = widest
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
	_mend.custom_minimum_size.x = LEAST_WIDTH
	_wants_map = false
	_say(words, WIDTH)
	_mend.disabled = false
	_appear()


func _show_only(parts: Array[Button]) -> void:
	for button: Button in [_lay, _mend, _first, _take_up]:
		button.visible = button in parts


func _is_low() -> bool:
	return get_viewport_rect().size.y < StatusPanel.LOW_SCREEN
