class_name RigWords
## What a guard rig is doing, in words.

const STATES: Array[String] = ["guards", "drives", "fights", "goes_home", "mending", "safe"]


## Its full health, with its upgrade if it has one.
static func full_health(rig: Dictionary, rigs: Dictionary) -> int:
	return rig.get("max_health", rigs.max_health)


## What it does now, as the end of a key.
static func state(rig: Dictionary, max_health: int) -> String:
	if rig.sheltered:
		return "mending" if rig.health < max_health else "safe"
	if rig.enemy != null:
		return "fights"
	if rig.home != null:
		return "goes_home"
	return "drives" if rig.has("route") else "guards"


## Whole sentences for the list of the map.
static func about(rig: Dictionary, max_health: int, in_zone := false) -> String:
	var words := _tr("rigs.about." + state(rig, max_health)).format({"number": rig.id, "health": rig.health, "max_health": max_health})
	return words + " " + _tr("rigs.about.in_zone") if in_zone else words


## "Rig 2", "Rigs 1 and 2", or how many they are.
static func names(ids: Array) -> String:
	if ids.size() == 1:
		return _tr("rigs.one").format({"number": ids[0]})
	if ids.size() > Orders.MOST_NAMES:
		return _tr("rigs.count").format({"count": ids.size()})
	return _tr("rigs.several").format({"numbers": Orders.names_of(ids.map(func(id: int) -> String: return str(id)))})


## A ram is a fighter as the guard rigs are, with a plow in place of a gun.
static func is_ram(snapshot: Dictionary, id: int) -> bool:
	return snapshot.get("rams", {}).get("all", []).any(func(ram: Dictionary) -> bool: return ram.fighter == id)


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
