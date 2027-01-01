class_name HiveWords
## What the hive is and does, in words. The simulation decides all of it.


static func nest(found: Dictionary, step: int, steps_per_second: int) -> String:
	if found.health == 0:
		return _tr("hive.nest.broken")
	var words := _tr("hive.nest.first" if found.first else "hive.nest").format(found)
	words += left(found, "hive.nest.leaves")
	if found.eats_pile != null:
		words += " " + _tr("hive.nest.eats").format({"seconds": MapTargets.seconds(found.eats_at_step - step, steps_per_second)})
	return words


## What a nest leaves on the ground, or will leave, after the sentence before. Empty if that is nothing.
static func left(nest_or_event: Dictionary, key: String) -> String:
	if nest_or_event.metal + nest_or_event.rare_metal == 0:
		return ""
	return " " + _tr(key if nest_or_event.rare_metal == 0 else key + ".rare").format(
			{"metal": nest_or_event.metal, "rare": nest_or_event.rare_metal})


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


## The tactics, with the one that does most harm first, so that a weakness comes before a loss.
static func _by_harm(tactics: Array, key := "harm_percent") -> Array:
	var sorted := tactics.duplicate()
	sorted.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a[key] > b[key])
	return sorted


## What does more or less than its usual harm now, such as "guns 200%, crews 67%".
static func changed_harm(hive: Dictionary) -> String:
	var parts: Array[String] = []
	for one: Dictionary in _by_harm(hive.tactics):
		if one.harm_percent != 100:
			parts.append(_tr("hive.share").format({"tactic": tactic(one.tactic, false), "percent": one.harm_percent}))
	return ", ".join(parts)


## Everything that it remembers: first what hurts it more than usual, then one line for each other
## tactic, and what grows against it.
static func memory(hive: Dictionary) -> String:
	var lines: Array[String] = []
	var more := _by_harm(hive.tactics).filter(func(one: Dictionary) -> bool: return one.harm_percent > 100)
	for one: Dictionary in more:
		lines.append(_tr("hive.memory.more").format({"tactic": tactic(one.tactic), "percent": one.harm_percent}))
	for one: Dictionary in hive.tactics:
		if one in more:
			if one.memory > 0:
				lines.append(_tr("hive.memory.only").format({"tactic": tactic(one.tactic), "memory": one.memory}))
			continue
		# Crews can do more harm because of guns, before the hive has seen any crew break a nest.
		lines.append(_tr("hive.memory.line" if one.memory > 0 else "hive.memory.line.none").format({"tactic": tactic(one.tactic), "memory": one.memory, "percent": one.harm_percent}))
	for one: Dictionary in more:
		if one.tactic in ["breaking", "guns"]:
			lines.append(_tr("hive.memory.why." + one.tactic))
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
	for one: Dictionary in hive.tactics:
		if one.growing != null:
			return growing(one.tactic)
		if most.is_empty() or one.memory > most.memory:
			most = one
	var changed := changed_harm(hive)
	if not changed.is_empty():
		return _tr("hive.short.harm").format({"shares": changed})
	if most.is_empty():
		return ""
	return _tr("hive.short.memory").format({"tactic": tactic(most.tactic, false), "memory": most.memory})


## How much harm the tactics do once the pods have hatched, such as "guns 50%, crews 250%".
static func _once_hatched(hive: Dictionary) -> String:
	var parts: Array[String] = []
	var changing: Array = hive.tactics.filter(func(one: Dictionary) -> bool: return one.percent_once_hatched != null)
	for one: Dictionary in _by_harm(changing, "percent_once_hatched"):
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
