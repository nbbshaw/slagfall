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
		lines.append(_tr("hive.memory.line").format({"tactic": tactic(one.tactic), "memory": one.memory, "percent": one.harm_percent}))
	for one: Dictionary in hive.tactics:
		if one.growing != null:
			lines.append(growing(one.tactic))
	return "\n".join(lines)


## The one thing that matters most, for a screen with room for one line.
static func short_memory(hive: Dictionary) -> String:
	var most := {}
	for one: Dictionary in hive.tactics:
		if one.growing != null:
			return growing(one.tactic)
		if most.is_empty() or _weight(one) > _weight(most):
			most = one
	if most.is_empty():
		return ""
	return _tr("hive.short.harm" if most.harm_percent != 100 else "hive.short.memory").format(
			{"tactic": tactic(most.tactic, most.harm_percent != 100), "memory": most.memory, "percent": most.harm_percent})


static func growing(name: String) -> String:
	return _tr("hive.pods.against").format({"tactic": tactic(name, false)})


## How much of the harm each tactic did, such as "crews 70%, called slag 30%".
static func shares(all: Array) -> String:
	var parts: Array[String] = []
	for one: Dictionary in all:
		parts.append(_tr("hive.share").format({"tactic": tactic(one.tactic, false), "percent": one.percent}))
	return ", ".join(parts)


## A tactic that the hive has answered matters more than one that it only remembers.
static func _weight(one: Dictionary) -> int:
	return absi(100 - one.harm_percent) * 1000 + one.memory


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
