class_name StagesFeature
extends RegionFeature
## The stages of taking a region, and the order that ends it: the proving fall. The simulation
## decides when a stage is over and when that order is allowed.

const PANEL := preload("res://scenes/stages/stages_panel.tscn")
## Two presses closer together than this, in milliseconds, count as one.
const TOO_SOON := 500

var _panel: StagesPanel = PANEL.instantiate()
var _button := new_button("CallProvingFall", "stages.call")
var _snapshot := {}
## What was chosen the last time.
var _choice := []
## Whether the button was pressed once, and when.
var _asks := false
var _asked_at := 0
## The stage that has begun since the last snapshot, or nothing.
var _new_stage := ""
var _outcome := ""


func _ready() -> void:
	_button.pressed.connect(_press_call)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("stages")


func top_panel() -> Control:
	return _panel


func buttons() -> Array[Button]:
	return [_button]


func clear() -> void:
	_snapshot = {}
	_new_stage = ""
	_outcome = ""
	_ask(false)
	_button.hide()
	_panel.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	_panel.show_snapshot(snapshot)
	_show_button()
	# Several stages can begin in one step. Only the one that lasts is worth a message.
	if not _new_stage.is_empty():
		var words := StagesPanel.in_stage(snapshot, "stages.begins." + _new_stage)
		# Without scouting, a run starts with the nests, and nobody had to find the first one.
		if _new_stage == "clear" and snapshot.has("hive") and snapshot.has("scouting"):
			words = tr("stages.begins.clear.hive.found")
		notice_wanted.emit(words)
		_new_stage = ""


func show_choice(_crew: int, _thing: int, _placing: bool) -> void:
	var choice := [orders.choice, orders.chosen]
	if choice != _choice:
		_choice = choice
		_ask(false)
	_show_button()


func show_event(event: Dictionary) -> void:
	match event.type:
		"stage_started":
			_new_stage = event.stage
		"proving_fall_called":
			# This says more than that the stage before it has begun.
			_new_stage = ""
			notice_wanted.emit(tr("stages.called." + event.reason).format({"fall": event.fall}))
		"run_ended":
			_outcome = event.outcome


func words_at(kind: String, _at: Vector2i) -> String:
	return "\n".join(StagesPanel.lines(_snapshot)) if kind == "pad" else ""


## Taking the region is the goal here, so it says that and not only that the outpost stands.
func end_title(outcome: String) -> String:
	return "stages.report.taken" if outcome == "survived" else ""


func reason() -> String:
	return StagesPanel.in_stage(_snapshot, "stages.report.not_taken." + _snapshot.stages.stage) if _outcome == "not_secured" else ""


## Nothing can take the proving fall back, so it needs a second press, as Restart does.
func _press_call() -> void:
	if not _asks:
		_ask(true)
		notice_wanted.emit(_question())
	elif Time.get_ticks_msec() - _asked_at >= TOO_SOON:
		_ask(false)
		order_given.emit({"type": "call_proving_fall"})


## Says what the call would bring, while the player can still leave it.
func _question() -> String:
	var wave: Variant = _snapshot.get("waves", {}).get("if_called")
	var key := "stages.question" + (".audit" if _ends_audit() else "") + (".wave" if wave != null else "")
	return tr(key).format({"fall": _snapshot.fall, "count": wave.count if wave != null else 0})


## Whether an audit is running that needs more falls than there would be.
func _ends_audit() -> bool:
	var audit: Variant = _snapshot.get("questions", {}).get("audit")
	return audit != null and audit.state == "running" and audit.last_fall > _snapshot.fall


## It is about the whole run, so it stays while a crew or anything else is chosen. Only a place
## for something new needs the row for itself. Choosing anything takes the question back.
func _show_button() -> void:
	_button.visible = (not _snapshot.is_empty() and _snapshot.stages.can_call_proving_fall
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
	_button.text = "stages.call_now" if on else "stages.call"
