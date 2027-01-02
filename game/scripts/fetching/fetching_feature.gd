class_name FetchingFeature
extends RegionFeature
## Bringing home crews that are down. A tap on one of them with a crew chosen does it too, in
## `Orders.pick`. Also warns of crews that could lose somebody, once people can die.

var _fetch := new_button("FetchCrew", "fetching.fetch")
var _snapshot := {}
var _crew := 0


func _ready() -> void:
	_fetch.pressed.connect(_press_fetch)
	KeyBindings.add_hint(_fetch, &"fetch")


func is_on(snapshot: Dictionary) -> bool:
	return not snapshot.crews.is_empty() and snapshot.crews[0].has("home")


func buttons() -> Array[Button]:
	return [_fetch]


func clear() -> void:
	_snapshot = {}
	_crew = 0
	_fetch.hide()


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_snapshot = snapshot


func show_choice(crew: int, _thing: int, _placing: bool) -> void:
	_crew = crew
	allow(_fetch, "" if _snapshot.outcome == null and _closest() != 0 else tr("fetching.nobody"))


func crew_notes() -> Dictionary[int, String]:
	var found: Dictionary[int, String] = {}
	for crew in _in_danger():
		found[crew.id] = tr("fetching.note.danger")
	return found


func words_for_crew(id: int) -> String:
	var crew := _find(id)
	if crew.get("health", 1) > 0:
		return ""
	if crew.home:
		return tr("fetching.list.home").format({"rare": crew.treatment_cost})
	return tr("fetching.list.outside") + (" " + tr("fetching.list.danger") if crew.get("in_danger", false) else "")


func show_event(event: Dictionary) -> void:
	match event.type:
		"phase_started":
			if event.phase == "warning":
				# Later, when the new snapshot is here and the screen has said its own words.
				_warn.call_deferred()
		"crew_brought_home":
			var crew := _find(event.other)
			if not crew.is_empty():
				# After the line that the crew which carried it has finished.
				notice_wanted.emit.call_deferred(tr("fetching.home").format({"crew": crew.name, "rare": event.treatment_cost}))


func _unhandled_key_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"fetch") and is_order_key(event, _fetch):
		_press_fetch()


func _press_fetch() -> void:
	if is_refused(_fetch):
		return
	order_given.emit({"type": "fetch_crew", "crew": _crew, "other": _closest()})


func _warn() -> void:
	var names := _in_danger().map(func(crew: Dictionary) -> String: return crew.name)
	if not names.is_empty():
		notice_wanted.emit(tr_n("fetching.danger", "fetching.danger.many", names.size()).format({"crews": Orders.names_of(names)}))


## Crews that could lose somebody where they lie, and that no shield covers now. Without deaths,
## nobody is.
func _in_danger() -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.health == 0 and crew.get("in_danger", false) and not _is_covered(crew):
			found.append(crew)
	return found


func _is_covered(crew: Dictionary) -> bool:
	return _snapshot.shields.any(func(shield: Dictionary) -> bool: return (
			shield.health > 0 and shield.ready_at_step <= _snapshot.step
			and Vector2(shield.x - crew.x, shield.y - crew.y).length() <= shield.radius))


## The crew that is down closest to the chosen one, or 0. One that somebody else fetches
## already does not count.
func _closest() -> int:
	var crew := _find(_crew)
	var closest := 0
	var least := INF
	if crew.is_empty() or crew.health == 0 or crew.task == "carry":
		return closest
	for other: Dictionary in _snapshot.crews:
		var distance := Vector2(other.x - crew.x, other.y - crew.y).length()
		if Orders.can_be_fetched(other) and not _is_fetched(other) and distance < least:
			least = distance
			closest = other.id
	return closest


func _is_fetched(other: Dictionary) -> bool:
	return _snapshot.crews.any(func(crew: Dictionary) -> bool: return (
			crew.task == "fetch" and crew.target_x == other.x and crew.target_y == other.y
			or crew.task == "carry" and crew.x == other.x and crew.y == other.y))


func _find(id: int) -> Dictionary:
	for crew: Dictionary in _snapshot.get("crews", []):
		if crew.id == id:
			return crew
	return {}
