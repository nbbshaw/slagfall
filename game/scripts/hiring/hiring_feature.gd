class_name HiringFeature
extends RegionFeature
## Hiring more crews during calm, and the food that they eat. The simulation says what both
## cost and who goes hungry.

const PANEL := preload("res://scenes/hiring/hire_panel.tscn")
## Two presses closer together than this are one hasty press, in milliseconds.
const TOO_SOON := 500

var _panel: HirePanel = PANEL.instantiate()
var _offer := new_button("Hiring", "hiring.offer")
var _snapshot := {}
var _open := false
var _pressed_at := 0
## Whether the player asked for the next rations. The outpost also buys some by itself.
var _asked_for_food := false
## Names of the crews that the last message was about, with its words and its step.
var _named: Array[String] = []
var _named_for := ""
var _named_at := -1


func _ready() -> void:
	_offer.toggle_mode = true
	_offer.theme_type_variation = &"ChoiceButton"
	_offer.pressed.connect(_press_offer)
	KeyBindings.add_hint(_offer, &"hire")
	_panel.hire_pressed.connect(_hire)
	_panel.ration_pressed.connect(_buy_ration)
	_panel.keep_fed_toggled.connect(func(on: bool) -> void: order_given.emit({"type": "keep_crews_fed", "on": on}))


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("hiring")


func order_panel() -> Control:
	return _panel


func offers() -> Array[Button]:
	return [_offer]


func clear() -> void:
	_snapshot = {}
	_open = false
	_asked_for_food = false
	_named.clear()
	_named_at = -1
	_offer.hide()
	_panel.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot
	_offer.visible = snapshot.outcome == null and snapshot.phase == "calm"
	if _open and not _offer.visible:
		# Later, because the screen is still taking in this snapshot.
		_close.call_deferred()


func show_choice(_crew: int, _thing: int, placing: bool) -> void:
	_open = placing
	_offer.set_pressed_no_signal(placing)
	if placing and _offer.visible:
		_panel.show_hiring(_snapshot)
	else:
		_panel.hide()


## The offer needs no place, so a tap on the map puts it away.
func place(_at: Vector2i, _thing: Dictionary) -> void:
	orders.clear()


func crew_notes() -> Dictionary[int, String]:
	var found: Dictionary[int, String] = {}
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.health > 0 and crew.get("food", "fed") != "fed":
			found[crew.id] = tr("hiring.note")
	return found


func words_for_crew(crew: int) -> String:
	for one: Dictionary in _snapshot.get("crews", []):
		if one.id == crew:
			return HiringWords.of_crew(one)
	return ""


func show_event(event: Dictionary) -> void:
	match event.type:
		"crew_hired":
			notice_wanted.emit(tr("hiring.hired").format({"crew": event.name}))
		"rations_bought":
			if _asked_for_food:
				notice_wanted.emit(tr("hiring.bought").format(event))
			_asked_for_food = false
		"rations_delivered":
			notice_wanted.emit(tr("hiring.delivered").format(event))
		"crews_kept_fed":
			notice_wanted.emit(tr("hiring.fed_by_outpost" if event.on else "hiring.fed_by_player"))
		"crew_food_changed":
			_tell("hiring." + event.food, event)
		"food_runs_out":
			_tell("hiring.runs_out", event)
		"order_refused":
			_asked_for_food = false


func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"hire") and is_order_key(event, _offer):
		if _open:
			_hire()
		else:
			_press_offer()


func _press_offer() -> void:
	_pressed_at = Time.get_ticks_msec()
	# Again, it closes.
	orders.place_with(self, "")


## Stays open, because the player may want food for the new crew or another one.
func _hire() -> void:
	if Time.get_ticks_msec() - _pressed_at < TOO_SOON:
		return
	_pressed_at = Time.get_ticks_msec()
	order_given.emit({"type": "hire_crew"})


func _buy_ration() -> void:
	_asked_for_food = true
	order_given.emit({"type": "buy_rations", "amount": 1})


func _close() -> void:
	if orders.placing == self:
		orders.clear()


## One message for all crews that the same thing happens to at once.
func _tell(key: String, event: Dictionary) -> void:
	if key != _named_for or event.step != _named_at:
		_named.clear()
		_named_for = key
		_named_at = event.step
	_named.append(_name_of(event))
	notice_wanted.emit(HiringWords.of_crews(key, _named))


func _name_of(event: Dictionary) -> String:
	for crew: Dictionary in sim.snapshot().crews:
		if crew.id == event.crew:
			return crew.name
	return tr("screen.crew.unknown")
