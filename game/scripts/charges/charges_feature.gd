class_name ChargesFeature
extends RegionFeature
## Charges: what a crew takes along to blow open a hot pile. Sends the chosen crew for one, and
## says who has one and what it does. A crew uses it by itself.

## How far a finger may slide in a tap, in layout units.
const TAP := 16.0

var _get := new_button("GetCharge", "")
var _snapshot := {}
var _crew := 0
## Why the chosen crew cannot go for one now, in a whole sentence, or nothing.
var _why_not := ""
var _tapped_at := Vector2.INF


func _ready() -> void:
	_get.pressed.connect(_press_get)
	_get.gui_input.connect(_on_button_input)
	KeyBindings.add_hint(_get, &"charge")


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("charges")


func buttons() -> Array[Button]:
	return [_get]


func clear() -> void:
	_snapshot = {}
	_crew = 0
	_get.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot


func show_choice(crew: int, _thing: int, _placing: bool) -> void:
	_crew = crew
	var one := _find(crew)
	# One that is on its way for a charge needs no button, and a phone has no room for it.
	_get.visible = (_snapshot.outcome == null and not one.is_empty() and one.health > 0
			and one.task != "fetch_charge")
	if not _get.visible:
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
		if not place.found:
			_why_not = tr("charges.nothing_makes_it").format(words)
	_get.text = tr("charges.get").format({"price": line.format(words)})
	# Others that are chosen may still go.
	_get.disabled = not _why_not.is_empty() and orders.chosen_crews().size() == 1


func words_for_crew(crew: int) -> String:
	if crew not in _snapshot.get("charges", {}).get("crews", []):
		return ""
	return tr("charges.carries").format({"rare": _snapshot.charges.least_rare_metal, "times": _snapshot.charges.gather_times})


func words_at(kind: String, _at: Vector2i) -> String:
	if kind != "pad" or _snapshot.is_empty():
		return ""
	var count := ChargeWords.in_store(_snapshot)
	return tr_n("charges.in_store", "charges.in_store.many", count).format({"count": count})


func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"charge") and is_order_key(event, _get):
		_press_get()


## A grey button takes no presses, but a tap on it should still say why. The tap ends where it began,
## or it was meant to scroll.
func _on_button_input(event: InputEvent) -> void:
	if event is not InputEventMouseButton or event.button_index != MOUSE_BUTTON_LEFT or not _get.disabled:
		return
	if event.pressed:
		_tapped_at = event.global_position
	elif event.global_position.distance_to(_tapped_at) <= TAP:
		_press_get()


func _press_get() -> void:
	if _get.disabled:
		notice_wanted.emit(_why_not)
		return
	# With several crews chosen, all go where the first one best goes.
	var crew := _find(_crew)
	var place := ChargeWords.place(crew, _snapshot)
	order_given.emit({"type": "fetch_charge", "crew": _crew, "building": place.building})
	# The order hides older messages, and may leave one of its own. It also lets go of the crew.
	if not place.has_enough and _find(crew.id).task == "fetch_charge":
		notice_wanted.emit(tr("charges.waits").format({"crew": crew.name,
				"goods": ChainWords.goods(_snapshot.charges.goods), "count": _snapshot.charges.goods_each,
				"held": ChargeWords.held(place.building, _snapshot)}))


func _find(id: int) -> Dictionary:
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.id == id:
			return crew
	return {}
