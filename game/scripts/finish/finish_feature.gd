class_name FinishFeature
extends RegionFeature
## The button that ends a run early, once nothing more can happen to the outpost. The simulation
## decides when that is.

var _button := new_button("FinishRun", "finish.button")
var _snapshot := {}
var _choice := []
## Whether the button was pressed once, and when.
var _asks := false
var _asked_at := 0


func _ready() -> void:
	_button.pressed.connect(_press)


func is_on(_snapshot_now: Dictionary) -> bool:
	return true


func buttons() -> Array[Button]:
	return [_button]


func clear() -> void:
	_snapshot = {}
	_ask(false)
	_button.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	_show_button()


func show_choice(_crew: int, _thing: int, _placing: bool) -> void:
	var choice := [orders.choice, orders.chosen]
	if choice != _choice:
		_choice = choice
		_ask(false)
	_show_button()


## Nothing can take it back, so it needs a second press, as the last stand does.
func _press() -> void:
	if not _asks:
		_ask(true)
		notice_wanted.emit(_question())
	elif Time.get_ticks_msec() - _asked_at >= StagesFeature.TOO_SOON:
		_ask(false)
		order_given.emit({"type": "finish_run"})


## Says what would be lost. Only rare metal counts for the score.
func _question() -> String:
	var rare: int = _snapshot.piles.reduce(func(sum: int, pile: Dictionary) -> int: return sum + pile.rare_metal, 0)
	# What a crew carries does not count before it is at the outpost.
	for crew: Dictionary in _snapshot.crews:
		rare += crew.get("load", {}).get("rare_metal", 0)
	var question := tr("finish.question" if rare > 0 else "finish.question.nothing").format({"rare": rare})
	# Waiting would not change that, but the player has to hear it before the run ends.
	if _snapshot.get("stages", {}).get("stage", "settle") != "settle":
		return tr("finish.question.not_taken") + " " + question
	return question


func _show_button() -> void:
	_button.visible = (_snapshot.get("can_finish", false) and _snapshot.outcome == null
			and orders.choice not in [Orders.Choice.PLACE, Orders.Choice.NEW_SHIELD])
	if not _button.visible:
		_ask(false)


func _ask(on: bool) -> void:
	if on == _asks:
		return
	_asks = on
	_asked_at = Time.get_ticks_msec()
	# The same width, so that no button moves under the finger.
	_button.custom_minimum_size.x = _button.size.x if on else 72.0
	_button.text = "finish.button.sure" if on else "finish.button"
