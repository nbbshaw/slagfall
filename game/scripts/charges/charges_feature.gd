class_name ChargesFeature
extends RegionFeature
## Charges: what a crew takes along to blow open a hot pile. Sends the chosen crew for one, and
## says who has one and what it does. A crew uses it by itself.

var _get := new_button("GetCharge", "")
var _snapshot := {}
var _crew := 0
## Why the chosen crew cannot go for one now, in a whole sentence, or nothing.
var _why_not := ""
## Whether this run has said what a charge does for a crew that took one by itself.
var _told := false


func _ready() -> void:
	_get.pressed.connect(_press_get)
	KeyBindings.add_hint(_get, &"charge")


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("charges")


func buttons() -> Array[Button]:
	return [_get]


func clear() -> void:
	_snapshot = {}
	_crew = 0
	_told = false
	_get.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot


func show_choice(crew: int, _thing: int, _placing: bool) -> void:
	_crew = crew
	var one := _find(crew)
	if one.is_empty() and not _snapshot.get("crews", []).is_empty():
		# A large screen shows the button also while no crew is chosen.
		one = _snapshot.crews[0]
	if one.is_empty() or _snapshot.outcome != null:
		allow(_get, tr("screen.refused.run_over"))
		return
	_why_not = ""
	var goods := ChainWords.goods(_snapshot.charges.goods)
	var words := {"crew": one.name, "goods": goods, "count": _snapshot.charges.goods_each,
			"held": ChargeWords.held(null, _snapshot)}
	var line := tr("charges.price")
	if crew in _snapshot.charges.crews:
		line = tr("charges.has_one")
		_why_not = tr("screen.refused.has_charge")
	else:
		var place := ChargeWords.place(one, _snapshot)
		if not place.has_enough:
			line = tr("charges.too_few")
		elif ChargeWords.guns_go_short(place.building, [one.id] + orders.chosen_crews(), _snapshot) \
				or not ChargeWords.mortars_miss(place.building, _snapshot).is_empty():
			line = tr("charges.price.guns")
		if not place.found:
			_why_not = tr("charges.nothing_makes_it").format(words)
	_get.text = tr("charges.get").format({"price": line.format(words)})
	if one.health == 0:
		_why_not = tr("screen.refused.crew_down")
	elif one.task == "fetch_charge":
		_why_not = tr("charges.on_its_way").format(words)
	# Others that are chosen may still go.
	allow(_get, _why_not if orders.chosen_crews().size() == 1 else tr("screen.crew.choose") if orders.chosen_crews().is_empty() else "")


func words_for_crew(crew: int) -> String:
	if crew not in _snapshot.get("charges", {}).get("crews", []):
		return ""
	return tr("charges.carries").format({"rare": _snapshot.charges.least_rare_metal, "times": _snapshot.charges.gather_times})


func words_at(kind: String, _at: Vector2i) -> String:
	if kind != "pad" or _snapshot.is_empty():
		return ""
	var count := ChargeWords.in_store(_snapshot)
	return tr_n("charges.in_store", "charges.in_store.many", count).format({"count": count})


## A crew in the shelter takes a charge without an order. One that was sent says so as it finishes.
func show_event(event: Dictionary) -> void:
	if event.type != "charge_taken" or _told or _snapshot.is_empty() or _find(event.crew).get("task") != "shelter":
		return
	_told = true
	notice_wanted.emit(tr("charges.taken_alone").format({"crew": _find(event.crew).name, "count": _snapshot.charges.goods_each,
			"goods": ChainWords.goods(_snapshot.charges.goods), "times": _snapshot.charges.gather_times}))


func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"charge") and is_order_key(event, _get):
		_press_get()


func _press_get() -> void:
	if is_refused(_get):
		return
	# With several crews chosen, all go where the first one best goes.
	var crew := _find(_crew)
	var place := ChargeWords.place(crew, _snapshot)
	var goods := ChainWords.goods(_snapshot.charges.goods)
	var chosen := orders.chosen_crews()
	order_given.emit({"type": "fetch_charge", "crew": _crew, "building": place.building})
	# The order lets go of the crews that took it. It may leave a message, such as the work they
	# left or why one refused, so these words go below it.
	var sent := chosen.filter(func(id: int) -> bool: return _find(id).get("task") == "fetch_charge")
	if sent.is_empty():
		return
	crew = _find(sent[0])
	var cost := ChargeWords.what_it_costs(place.building, _snapshot)
	if place.has_enough and not cost.is_empty():
		news_wanted.emit("%s %s" % [tr("charges.goes").format({"crew": crew.name}), cost])
	elif not place.has_enough:
		news_wanted.emit(tr("charges.waits").format({"crew": crew.name,
				"goods": goods, "count": _snapshot.charges.goods_each,
				"held": ChargeWords.held(place.building, _snapshot)}))


func _find(id: int) -> Dictionary:
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.id == id:
			return crew
	return {}
