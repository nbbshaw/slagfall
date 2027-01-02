class_name VentWords
## What the screen says about vents.


static func open(snapshot: Dictionary, steps_per_second: int) -> String:
	return _tr("vents.open").format({"seconds": seconds_left(snapshot, steps_per_second), "rare": rare_left(snapshot)})


static func closed(snapshot: Dictionary) -> String:
	return _tr("vents.later" if is_early(snapshot) else "vents.closed").format(
			{"fall": snapshot.vents.from_fall, "rare": snapshot.vents.rare_metal})


static func on_map(snapshot: Dictionary, is_open: bool, steps_per_second: int) -> String:
	if is_open:
		return _tr("vents.map.open").format({"seconds": seconds_left(snapshot, steps_per_second), "rare": rare_left(snapshot)})
	return _tr("vents.map.later" if is_early(snapshot) else "vents.map.closed").format({"fall": snapshot.vents.from_fall})


static func seconds_left(snapshot: Dictionary, steps_per_second: int) -> int:
	return ceili(float(snapshot.vents.closes_at_step - snapshot.step) / steps_per_second)


static func rare_left(snapshot: Dictionary) -> int:
	return pile(snapshot).get("rare_metal", 0)


## The open one, as the pile that it holds, or nothing.
static func pile(snapshot: Dictionary) -> Dictionary:
	for one: Dictionary in snapshot.piles:
		if one.id == snapshot.vents.pile:
			return one
	return {}


## Whether none has opened yet.
static func is_early(snapshot: Dictionary) -> bool:
	var first: int = snapshot.vents.from_fall
	return snapshot.fall < first or (snapshot.fall == first and snapshot.phase != "salvage")


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
