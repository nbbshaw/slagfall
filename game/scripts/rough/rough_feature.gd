class_name RoughFeature
extends RegionFeature
## Landing zones that show as a rough area at first, and exactly only seconds before their slag
## lands. The map draws both as it draws every zone. This says which crews have to leave.

## The zones that told of each crew, until they are gone.
var _told: Dictionary[int, Array] = {}
var _snapshot := {}
var _steps_per_second := 1


func is_on(snapshot: Dictionary) -> bool:
	return not _told.is_empty() or snapshot.zones.any(
			func(zone: Dictionary) -> bool: return zone.has("rough") or zone.has("lands_at_step"))


func clear() -> void:
	_told.clear()
	_snapshot = {}


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	if _snapshot.is_empty():
		_find_told(snapshot)
	_snapshot = snapshot
	_steps_per_second = steps_per_second
	var here: Array = snapshot.zones.map(func(zone: Dictionary) -> int: return zone.zone)
	for crew: int in _told.keys():
		_told[crew] = _told[crew].filter(func(zone: int) -> bool: return zone in here)
		if _told[crew].is_empty():
			_told.erase(crew)


## The events came before a saved run went on, so the crews that they told of have to be found.
func _find_told(snapshot: Dictionary) -> void:
	for zone: Dictionary in snapshot.zones:
		if not zone.has("lands_at_step"):
			continue
		for crew: Dictionary in snapshot.crews:
			if _is_in_reach(crew, zone):
				var told: Array = _told.get_or_add(crew.id, [])
				told.append(zone.zone)


static func _is_in_reach(crew: Dictionary, zone: Dictionary) -> bool:
	var at := Vector2(crew.x, crew.y)
	return at.distance_to(FallForecast.nearest(zone, at)) < zone.radius + zone.blast_radius


func show_event(event: Dictionary) -> void:
	if event.type != "crew_in_zone":
		return
	if event.crew not in _told:
		_told[event.crew] = []
	if event.zone not in _told[event.crew]:
		_told[event.crew].append(event.zone)
	var now := sim.snapshot()
	show_snapshot(now, sim.steps_per_second())
	var names: Array = now.crews.filter(func(crew: Dictionary) -> bool: return _lands_on(crew) > 0).map(
			func(crew: Dictionary) -> String: return crew.name)
	if not names.is_empty():
		notice_wanted.emit(tr("rough.leave").format({"crews": Orders.names_of(names)}))


func crew_notes() -> Dictionary[int, String]:
	var notes: Dictionary[int, String] = {}
	for crew: Dictionary in _snapshot.get("crews", []):
		var at := _lands_on(crew)
		if at > 0:
			notes[crew.id] = tr("rough.crew").format({"seconds": seconds_to(at, _snapshot.step, _steps_per_second)})
	return notes


func crews_to_move() -> Array[int]:
	var crews: Array[int] = []
	crews.assign(crew_notes().keys())
	return crews


## The step at which slag could hurt this crew where it is now, the first if there are more. 0 if it
## is down, and once it is safe or has left, also if it comes back into a zone after that and leaves it again.
func _lands_on(crew: Dictionary) -> int:
	if crew.id not in _told or crew.health == 0 or CrewShape.is_sheltered(crew) or WeatherFeature.is_covered(_snapshot, Vector2i(crew.x, crew.y)):
		return 0
	var first := 0
	for zone: Dictionary in _snapshot.zones:
		if zone.zone in _told[crew.id] and zone.has("lands_at_step") and _is_in_reach(crew, zone):
			first = zone.lands_at_step if first == 0 else mini(first, zone.lands_at_step)
	return first


## Whether the player knows only roughly where some of the slag lands.
static func hides_places(snapshot: Dictionary) -> bool:
	return snapshot.zones.any(func(zone: Dictionary) -> bool: return zone.get("rough", false))


## What the warning says of the dotted areas. They narrow down if `narrows` in falls.json is on.
static func warning_words(rules := _rules()) -> String:
	return "rough.warning.narrows" if rules.get("narrows", {}).get("on", false) else "rough.warning"


static func _rules() -> Dictionary:
	return JSON.parse_string(FileAccess.get_file_as_string(AccessibilitySection.FALL_RULES)).get("rough", {})


static func seconds_to(at_step: int, step: int, steps_per_second: int) -> int:
	return maxi(ceili(float(at_step - step) / steps_per_second), 0)
