class_name HiveWords
## What the hive is and does, in words. The simulation decides all of it.


static func nest(found: Dictionary, step: int, steps_per_second: int) -> String:
	if found.health == 0:
		return _tr("hive.nest.broken")
	var words := _tr("hive.nest.first" if found.first else "hive.nest").format(found)
	if found.eats_pile != null:
		words += " " + _tr("hive.nest.eats").format({"seconds": MapTargets.seconds(found.eats_at_step - step, steps_per_second)})
	return words


static func watcher(found: Dictionary) -> String:
	var words := _tr("hive.watcher." + found.state)
	if found.flight != null:
		var way := Vector2(found.flight.x - found.x, found.flight.y - found.y)
		if way != Vector2.ZERO:
			words += " " + _tr("hive.watcher.way").format({"way": _tr("weather.gale.way." + MapTargets.direction(way))})
	return words


## The name of a way to hurt the hive, as at the start of a sentence or inside one.
static func tactic(name: String, at_start := true) -> String:
	var words := _tr("hive.tactic." + name)
	return words[0].to_upper() + words.substr(1) if at_start else words


## Everything that it remembers, one line for each tactic, and what grows against it.
static func memory(hive: Dictionary) -> String:
	var lines: Array[String] = []
	for one: Dictionary in hive.tactics:
		# Crews can do more harm because of guns, before the hive has seen any crew break a nest.
		lines.append(_tr("hive.memory.line" if one.memory > 0 else "hive.memory.line.none").format({"tactic": tactic(one.tactic), "memory": one.memory, "percent": one.harm_percent}))
	if hive.tactics.any(func(one: Dictionary) -> bool: return one.harm_percent > 100):
		lines.append(_tr("hive.memory.burrowers"))
	for one: Dictionary in hive.tactics:
		if one.growing != null:
			lines.append(growing(one.tactic))
	var later := _once_hatched(hive)
	if not later.is_empty():
		lines.append(_tr("hive.memory.once_hatched").format({"shares": later}))
	return "\n".join(lines)


## The one thing that matters most, for a screen with room for one line.
static func short_memory(hive: Dictionary) -> String:
	var later := _once_hatched(hive)
	if not later.is_empty():
		return _tr("hive.short.once_hatched").format({"shares": later})
	var most := {}
	var changed: Array[String] = []
	for one: Dictionary in hive.tactics:
		if one.growing != null:
			return growing(one.tactic)
		if one.harm_percent != 100:
			changed.append(_tr("hive.share").format({"tactic": tactic(one.tactic, false), "percent": one.harm_percent}))
		if most.is_empty() or one.memory > most.memory:
			most = one
	if not changed.is_empty():
		return _tr("hive.short.harm").format({"shares": ", ".join(changed)})
	if most.is_empty():
		return ""
	return _tr("hive.short.memory").format({"tactic": tactic(most.tactic, false), "memory": most.memory})


## How much harm the tactics do once the pods have hatched, such as "guns 50%, crews 250%".
static func _once_hatched(hive: Dictionary) -> String:
	var parts: Array[String] = []
	for one: Dictionary in hive.tactics:
		# The rules send this number only since a later change.
		if one.get("percent_once_hatched") != null:
			parts.append(_tr("hive.share").format({"tactic": tactic(one.tactic, false), "percent": one.percent_once_hatched}))
	return ", ".join(parts)


static func growing(name: String) -> String:
	return _tr("hive.pods.against").format({"tactic": tactic(name, false)})


## How much of the harm each tactic did, such as "crews 70%, called slag 30%".
static func shares(all: Array) -> String:
	var parts: Array[String] = []
	for one: Dictionary in all:
		parts.append(_tr("hive.share").format({"tactic": tactic(one.tactic, false), "percent": one.percent}))
	return ", ".join(parts)


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
