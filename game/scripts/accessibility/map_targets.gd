class_name MapTargets
extends RefCounted
## Everything on the map that can be chosen, as a list with words for each, for players who
## do not use the map itself. `Orders.pick` takes an entry and does what a tap on it does.

const DIRECTIONS: Array[String] = ["east", "south_east", "south", "south_west",
		"west", "north_west", "north", "north_east"]
## Distances and times are rounded to this, so that the words do not change all the time.
const ROUND_TO := 5


## Returns {kind, id, x, y, text} for each thing, always in the same order. The words of an
## entry are whole sentences on their own lines, the most important first.
func list(snapshot: Dictionary, steps_per_second: int) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	if snapshot.is_empty():
		return found
	found.append(_entry(snapshot, "pad", 0, snapshot.pad, _pad(snapshot.pad), snapshot.pad.radius))
	for crew: Dictionary in snapshot.crews:
		found.append(_entry(snapshot, "crew", crew.id, crew, _crew(crew, snapshot), 0))
	for shield: Dictionary in snapshot.shields:
		found.append(_entry(snapshot, "shield", shield.id, shield, _shield(shield, snapshot, steps_per_second), 0))
	for zone: Dictionary in snapshot.zones:
		found.append(_entry(snapshot, "zone", zone.zone, zone, _zone(zone), 0))
	for pile: Dictionary in snapshot.piles:
		found.append(_entry(snapshot, "pile", pile.id, pile, _pile(pile, snapshot, steps_per_second), 0))
	return found


## An entry for open ground, given how far it is from the pad along each side of the map.
func place(snapshot: Dictionary, x: int, y: int) -> Dictionary:
	var way := Vector2i(x - snapshot.pad.x, y - snapshot.pad.y)
	var side := ("north" if way.y <= 0 else "south") + ("_east" if way.x >= 0 else "_west")
	var lines: Array[String] = [tr("accessibility.place." + side).format({
			"down": roundi(absi(way.y) / Ground.UNITS_PER_METRE), "across": roundi(absi(way.x) / Ground.UNITS_PER_METRE)})]
	var danger := _danger(snapshot, "place", {"x": x, "y": y}, 0)
	if not danger.is_empty():
		lines.append(danger)
	return {"kind": "place", "id": 0, "x": x, "y": y, "text": "\n".join(lines)}


## Says how far a position is from the middle of the pad, and which way. North is up.
func where(x: int, y: int, pad: Dictionary) -> String:
	var way := Vector2(x - pad.x, y - pad.y)
	if way.length() <= pad.radius:
		return tr("accessibility.where.pad")
	var metres := maxi(roundi(way.length() / Ground.UNITS_PER_METRE / ROUND_TO) * ROUND_TO, ROUND_TO)
	var direction := DIRECTIONS[posmod(roundi(way.angle() / (TAU / DIRECTIONS.size())), DIRECTIONS.size())]
	var key := "accessibility.where." + direction
	return tr_n(key, key + ".many", metres).format({"metres": metres})


func _entry(snapshot: Dictionary, kind: String, id: int, thing: Dictionary, words: String, size: int) -> Dictionary:
	var lines: Array[String] = [words]
	if kind != "pad":
		lines.append(where(thing.x, thing.y, snapshot.pad))
	var danger := _danger(snapshot, kind, thing, size)
	if not danger.is_empty():
		lines.append(danger)
	return {"kind": kind, "id": id, "x": thing.x, "y": thing.y, "text": "\n".join(lines)}


func _pad(pad: Dictionary) -> String:
	return tr("accessibility.pad").format({"health": pad.health, "max_health": pad.max_health})


func _crew(crew: Dictionary, snapshot: Dictionary) -> String:
	var state: String = crew.task
	if crew.can_be_treated:
		state = "treatable"
	elif crew.health == 0:
		state = "down"
	elif CrewShape.is_sheltered(crew):
		state = "safe"
	return tr("accessibility.crew." + state).format({"crew": crew.name, "number": crew.id,
			"health": crew.health, "max_health": crew.max_health, "rare": snapshot.treatment_cost})


func _shield(shield: Dictionary, snapshot: Dictionary, steps_per_second: int) -> String:
	var state := "working"
	if shield.health == 0:
		state = "broken"
	elif shield.ready_at_step > snapshot.step:
		state = "setting_up"
	return tr("accessibility.shield." + state).format({"number": shield.id, "health": shield.health,
			"max_health": shield.max_health,
			"seconds": _seconds(shield.ready_at_step - snapshot.step, steps_per_second)})


func _zone(zone: Dictionary) -> String:
	return tr("accessibility.zone.%d" % zone.likely_size).format({
			"metres": roundi((zone.radius + zone.blast_radius) / Ground.UNITS_PER_METRE)})


func _pile(pile: Dictionary, snapshot: Dictionary, steps_per_second: int) -> String:
	if pile.rare_metal == 0:
		return tr("accessibility.pile.plain").format({"metal": pile.metal})
	var cools: bool = pile.cools_at_step != null and pile.rare_metal_after_cooling < pile.rare_metal
	var words := {"metal": pile.metal, "rare": pile.rare_metal}
	if cools:
		words["rare_later"] = pile.rare_metal_after_cooling
		words["seconds"] = _seconds(pile.cools_at_step - snapshot.step, steps_per_second)
	return tr("accessibility.pile.%s.%d" % ["cooling" if cools else "steady", clampi(pile.heat, 0, 3)]).format(words)


## Says when the forecast slag could do harm here. crates/sim/FORMATS.md says how far it reaches.
func _danger(snapshot: Dictionary, kind: String, thing: Dictionary, size: int) -> String:
	if kind in ["zone", "pile"] or (kind == "crew" and CrewShape.is_sheltered(thing)):
		return ""
	for zone: Dictionary in snapshot.zones:
		# A shield is hit by what comes down on it, and other things by the blast.
		var reach: int = zone.radius + (thing.radius if kind == "shield" else zone.blast_radius + size)
		if _distance(zone, thing) <= reach:
			if kind != "shield" and _is_covered(snapshot, thing):
				return tr("accessibility.danger.covered")
			return tr("accessibility.danger." + kind)
	return ""


func _is_covered(snapshot: Dictionary, thing: Dictionary) -> bool:
	return snapshot.shields.any(func(shield: Dictionary) -> bool:
		return (shield.health > 0 and shield.ready_at_step <= snapshot.step
				and _distance(shield, thing) <= shield.radius))


func _distance(from: Dictionary, to: Dictionary) -> float:
	return Vector2(to.x - from.x, to.y - from.y).length()


func _seconds(steps: int, steps_per_second: int) -> int:
	return ceili(float(steps) / steps_per_second / ROUND_TO) * ROUND_TO
