class_name WaveWords
## What there is to say about waves of enemies, from the snapshot alone.

## Those that have a name, the most dangerous first. All others are just machines.
const KINDS: Array[String] = ["lobber", "roofback", "climber"]


## Takes the place of the clock while a calm, or the end of the run, waits for a wave.
## Nothing while the clock runs as usual.
static func waiting(snapshot: Dictionary, steps_per_second: int) -> String:
	var until: Variant = snapshot.get("waves", {}).get("phase_waits_until_step")
	# The end of the phase then stays one step ahead.
	if until == null or snapshot.outcome != null or snapshot.phase_ends_at_step - snapshot.step > 1:
		return ""
	var seconds := ceili(float(until - snapshot.step) / steps_per_second)
	return _tr("waves.wait.end" if snapshot.phase == "salvage" else "waves.wait.fall").format({
			"time": "%d:%02d" % [seconds / 60, seconds % 60]})


## A line for the wave that is here and one for the next. The second can be left out while a
## whole fall still comes before that wave.
## `in_short` names only the most dangerous kind of machine.
static func news(snapshot: Dictionary, with_far := true, in_short := false) -> String:
	var waves: Dictionary = snapshot.waves
	var lines: Array[String] = []
	if snapshot.outcome != null:
		return ""
	if waves.here != null:
		# `enemies` leaves out those that scouting hides, and `left` counts them too.
		lines.append(_tr("waves.here.last_stand" if waves.here.last_stand else "waves.here").format(
				{"left": waves.here.left, "count": waves.here.count}))
	if waves.coming != null and (with_far or not _is_far(snapshot)):
		lines.append(coming(waves.coming, waves.coming.fall == snapshot.fall, in_short))
	return "\n".join(lines)


static func _is_far(snapshot: Dictionary) -> bool:
	return snapshot.waves.coming.fall > snapshot.fall and snapshot.phase in ["calm", "warning"]


## When the next wave comes, and how large it is. `soon` is whether it is for this fall. Any other
## has its number, because "next" was taken for the one that comes down next.
static func coming(wave: Dictionary, soon: bool, in_short := false) -> String:
	var when := "next_calm" if wave.timing == "in_calm" else "this_fall" if soon else "next_fall"
	var key: String = ("waves.last_stand." if wave.get("last_stand", false) else "waves.coming.") + when
	var words := _count(key, wave.count).format({"fall": wave.fall})
	var others := kinds(wave, in_short)
	return words if others.is_empty() else _tr("waves.with_kinds").format({"wave": words, "kinds": others})


## Everyone in a wave but marchers, such as "1 Lobber and 2 Climbers". Empty for marchers only.
static func kinds(wave: Dictionary, in_short := false) -> String:
	var names := []
	for kind in KINDS:
		for part: Dictionary in wave.get("kinds", []):
			if part.kind == kind and not (in_short and names.size() > 0):
				names.append(_count("waves.kinds." + kind, part.count))
	return "" if names.is_empty() else Orders.names_of(names)


## An enemy, in whole sentences for the list of the map. `thrower` is what `lobber` says of it.
static func enemy(found: Dictionary, thrower := {}) -> String:
	var words: String
	if found.kind not in KINDS:
		words = _tr("waves.enemy" + _state(found))
	elif thrower.get("stands", false):
		words = _count("waves.lobber.stands", thrower.shells)
	elif thrower.get("shells", 1) == 0:
		words = _tr("waves.lobber.spent")
	elif found.get("on_wall") != null:
		words = _tr("waves.climber.on_wall")
	else:
		words = _tr("waves.other" + _state(found)).format({"name": _tr("waves.kind." + found.kind)})
	words = words.format({"health": found.health, "max_health": found.max_health})
	return words + " " + _tr("waves.covered") if found.get("covered", false) else words


static func _state(found: Dictionary) -> String:
	return ".at_pad" if found.at_pad else ".stopped" if found.get("stopped", false) else ""


static func how_to_fight(kind: String) -> String:
	return _tr("waves.how_to_fight" + ("." + kind if kind in KINDS else ""))


## What the snapshot says of a lobber besides what it says of every enemy. Empty for other kinds.
static func lobber(snapshot: Dictionary, id: int) -> Dictionary:
	for one: Dictionary in snapshot.get("lobbers", {}).get("all", []):
		if one.enemy == id:
			return one
	return {}


static func _count(key: String, count: int) -> String:
	return String(TranslationServer.translate_plural(key, key + ".many", count)).format({"count": count})


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
