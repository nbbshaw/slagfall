class_name LevelsFeature
extends RegionFeature
## Levels of the outpost. Each one brings a crew that is good at one kind of work, and the player
## picks which. The simulation says what a level costs and how fast each crew works.

const PANEL := preload("res://scenes/levels/level_panel.tscn")
const JOBS: Array[String] = ["gatherer", "builder"]
## Two presses closer together than this are one hasty press, in milliseconds.
const TOO_SOON := 500

var _panel: LevelPanel = PANEL.instantiate()
var _offer := new_button("LevelUp", "levels.offer")
var _snapshot := {}
var _open := false
## The kind of crew the player chose, or empty.
var _picked := ""
var _picked_at := 0


func _ready() -> void:
	_offer.toggle_mode = true
	_offer.theme_type_variation = &"ChoiceButton"
	_offer.pressed.connect(open_at_outpost)
	KeyBindings.add_hint(_offer, &"level_up")
	KeyBindings.add_hint(_panel.find_child("BuyLevel"), &"fit_upgrade")
	_panel.job_pressed.connect(_pick)
	_panel.buy_pressed.connect(_buy)
	_panel.refused.connect(notice_wanted.emit)


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("levels")


func order_panel() -> Control:
	return _panel


func offers() -> Array[Button]:
	return [_offer]


func opens_at_outpost() -> bool:
	return _offer.visible and not _offer.disabled


## Again, it closes.
func open_at_outpost() -> void:
	orders.place_with(self, "")


func clear() -> void:
	_snapshot = {}
	_open = false
	_picked = ""
	_offer.hide()
	_panel.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	if snapshot.outcome == null and snapshot.levels.next != null:
		allow(_offer, "" if snapshot.phase == "calm" else tr("screen.refused.not_calm"))
	else:
		_offer.hide()
	if _open and not opens_at_outpost():
		# Later, because the screen is still taking in this snapshot.
		_close.call_deferred()


func show_choice(_crew: int, _thing: int, placing: bool) -> void:
	if placing != _open:
		_picked = ""
	_open = placing
	_offer.set_pressed_no_signal(placing)
	if placing and opens_at_outpost():
		_panel.show_level(_snapshot, _picked)
	else:
		_panel.hide()


## The offer needs no place, so a tap on the map puts it away.
func place(_at: Vector2i, _thing: Dictionary) -> void:
	orders.clear()


func words_at(kind: String, _at: Vector2i) -> String:
	return tr("levels.list").format({"level": _snapshot.levels.level}) if kind == "pad" else ""


func words_for_crew(crew: int) -> String:
	for one: Dictionary in _snapshot.get("crews", []):
		if one.id == crew:
			return LevelWords.of_crew(one)
	return ""


func show_event(event: Dictionary) -> void:
	if event.type == "level_bought":
		notice_wanted.emit(tr("levels.bought." + event.specialist).format({"level": event.level, "crew": event.name}))
		if _open:
			_close.call_deferred()


func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"level_up") and is_order_key(event, _offer):
		if is_refused(_offer):
			return
		if _open:
			# With keys, each press goes on to the other kind.
			_pick(JOBS[(JOBS.find(_picked) + 1) % JOBS.size()])
		else:
			open_at_outpost()
	elif event.is_action_pressed(&"fit_upgrade") and _open and is_order_key(event, _offer) and not is_refused(_panel.buy_button()):
		_buy()


func _pick(job: String) -> void:
	_picked = job
	_picked_at = Time.get_ticks_msec()
	_panel.show_level(_snapshot, _picked)


func _buy() -> void:
	# A double tap on a kind must not pay, should the button have moved there.
	if Time.get_ticks_msec() - _picked_at >= TOO_SOON:
		order_given.emit({"type": "buy_level", "specialist": _picked})


func _close() -> void:
	if orders.placing == self:
		orders.clear()
