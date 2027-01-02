class_name MapTargets
extends RefCounted
## Everything on the map that can be chosen, as a list with words for each, for players who
## do not use the map itself. `Orders.pick` takes an entry and does what a tap on it does.

const DIRECTIONS: Array[String] = ["east", "south_east", "south", "south_west",
		"west", "north_west", "north", "north_east"]
## Distances and times are rounded to this, so that the words do not change all the time.
const ROUND_TO := 5


## Returns {kind, id, x, y, text} for each thing, always in the same order. The words of an
## entry are whole sentences on their own lines, the most important first. The things of
## features keep their own fields, and come before zones, because they belong to the player.
func list(snapshot: Dictionary, steps_per_second: int, from_features: Array[Dictionary] = []) -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	if snapshot.is_empty():
		return found
	found.append(_entry(snapshot, "pad", 0, snapshot.pad, _pad(snapshot), snapshot.pad.radius))
	for crew: Dictionary in snapshot.crews:
		found.append(_entry(snapshot, "crew", crew.id, crew, _crew(crew, snapshot), 0))
	for shield: Dictionary in snapshot.shields:
		found.append(_entry(snapshot, "shield", shield.id, shield, _shield(shield, snapshot, steps_per_second), 0))
	for thing in from_features:
		found.append(thing.merged({"text": thing.text + "\n" + where(thing.x, thing.y, snapshot.pad)}, true))
	for zone: Dictionary in snapshot.zones:
		found.append(_entry(snapshot, "zone", zone.zone, zone, _timed_zone(zone, snapshot, steps_per_second), 0))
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


## The compass word for a way over the map.
static func direction(way: Vector2) -> String:
	return DIRECTIONS[posmod(roundi(way.angle() / (TAU / DIRECTIONS.size())), DIRECTIONS.size())]


## Says how far a position is from the middle of the pad, and which way. North is up.
func where(x: int, y: int, pad: Dictionary) -> String:
	var way := Vector2(x - pad.x, y - pad.y)
	if way.length() <= pad.radius:
		return tr("accessibility.where.pad")
	var metres := maxi(roundi(way.length() / Ground.UNITS_PER_METRE / ROUND_TO) * ROUND_TO, ROUND_TO)
	var key := "accessibility.where." + direction(way)
	return tr_n(key, key + ".many", metres).format({"metres": metres})


func _entry(snapshot: Dictionary, kind: String, id: int, thing: Dictionary, words: String, size: int) -> Dictionary:
	var lines: Array[String] = [words]
	if kind != "pad":
		lines.append(where(thing.x, thing.y, snapshot.pad))
	var danger := _danger(snapshot, kind, thing, size)
	if not danger.is_empty():
		lines.append(danger)
	return {"kind": kind, "id": id, "x": thing.x, "y": thing.y, "text": "\n".join(lines)}


## The pad comes first in the list, so it also says what the next fall brings.
func _pad(snapshot: Dictionary) -> String:
	var pad: Dictionary = snapshot.pad
	var words := tr("accessibility.pad").format({"health": pad.health, "max_health": pad.max_health})
	for more: String in [FallForecast.words(snapshot), CalmLength.words(snapshot)]:
		if not more.is_empty():
			words += "\n" + more
	return words


func _crew(crew: Dictionary, snapshot: Dictionary) -> String:
	var state: String = crew.task
	if crew.can_be_treated:
		state = "treatable"
	elif crew.health == 0:
		state = "down"
	elif CrewShape.is_sheltered(crew):
		state = "healing" if ShelterWords.is_healing(crew) else "safe"
	return tr("accessibility.crew." + state).format({"crew": crew.name, "number": crew.id,
			"health": crew.health, "max_health": crew.max_health, "rate": ShelterWords.heal_per_second(),
			"rare": Orders.price_to_treat(crew, snapshot)}) \
			+ UpgradeWords.fitted(snapshot, "crew", crew.id)


func _shield(shield: Dictionary, snapshot: Dictionary, steps_per_second: int) -> String:
	var state := "working"
	if shield.health == 0:
		state = "broken"
	elif shield.ready_at_step > snapshot.step:
		state = "setting_up"
	var words := tr("accessibility.shield." + state).format({"number": shield.id, "health": shield.health,
			"max_health": shield.max_health,
			"seconds": seconds(shield.ready_at_step - snapshot.step, steps_per_second)})
	if shield.health > 0 and snapshot.get("power", {}).get("is_short", false):
		words += " " + tr("power.shield").format({"times": PowerPanel.times(snapshot.power)})
	return words + UpgradeWords.fitted(snapshot, "shield", shield.id)


## With whether only its rough area shows yet, or when its slag lands if the simulation says so.
func _timed_zone(zone: Dictionary, snapshot: Dictionary, steps_per_second: int) -> String:
	var words := _zone(zone, snapshot)
	if zone.get("rough", false):
		return words + " " + tr("accessibility.zone.rough")
	if zone.has("lands_at_step"):
		return words + " " + tr("accessibility.zone.lands").format(
				{"seconds": seconds(zone.lands_at_step - snapshot.step, steps_per_second)})
	return words


func _zone(zone: Dictionary, snapshot: Dictionary) -> String:
	if not zone.has("drifts_to"):
		return _still_zone(zone, snapshot)
	var words := tr("weather.gale.called").format({"size": zone.likely_size,
			"metres": roundi(zone.blast_radius / Ground.UNITS_PER_METRE)}) if zone.radius == 0 else _still_zone(zone, snapshot)
	var drift := Vector2(zone.drifts_to.x - zone.x, zone.drifts_to.y - zone.y)
	if drift == Vector2.ZERO:
		return words
	return words + " " + tr("weather.gale.zone").format({"way": tr("weather.gale.way." + direction(drift)),
			"metres": maxi(roundi(drift.length() / Ground.UNITS_PER_METRE), 1)})


func _still_zone(zone: Dictionary, snapshot: Dictionary) -> String:
	if FallForecast.is_certain(zone):
		return tr("accessibility.zone.certain").format({"size": zone.likely_size,
				"metres": roundi(zone.blast_radius / Ground.UNITS_PER_METRE)})
	if FallForecast.is_unknown(zone):
		return tr("weather.dust_storm.zone").format({"metres": roundi((zone.radius + zone.blast_radius) / Ground.UNITS_PER_METRE)})
	if FallForecast.hides_a_huge_one(snapshot):
		var blast := FallForecast.worst_blast(zone, snapshot)
		return tr("accessibility.zone.unsure").format({"metres": roundi((zone.radius + blast) / Ground.UNITS_PER_METRE)})
	return tr("accessibility.zone.%d" % mini(zone.likely_size, FallForecast.HUGE)).format({
			"metres": roundi((zone.radius + zone.blast_radius) / Ground.UNITS_PER_METRE)})


func _pile(pile: Dictionary, snapshot: Dictionary, steps_per_second: int) -> String:
	if pile.get("scrap", false):
		return tr("accessibility.pile.scrap").format({"metal": pile.metal})
	if pile.get("vent", false):
		return VentWords.open(snapshot, steps_per_second)
	var weathered := ""
	if pile.get("cracked", false):
		weathered = " " + tr("weather.cold_snap.cracked")
	elif pile.get("dusted", false):
		weathered = " " + tr("weather.dust_storm.dusted")
	if pile.rare_metal == 0:
		return tr("accessibility.pile.plain").format({"metal": pile.metal}) + weathered
	var cools: bool = pile.cools_at_step != null and pile.rare_metal_after_cooling < pile.rare_metal
	var words := {"metal": pile.metal, "rare": pile.rare_metal}
	if cools:
		words["rare_later"] = pile.rare_metal_after_cooling
		words["seconds"] = seconds(pile.cools_at_step - snapshot.step, steps_per_second)
	return tr("accessibility.pile.%s.%d" % ["cooling" if cools else "steady", clampi(pile.heat, 0, 3)]).format(words) + weathered


## Says when the forecast slag could do harm here. crates/sim/FORMATS.md says how far it reaches.
func _danger(snapshot: Dictionary, kind: String, thing: Dictionary, size: int) -> String:
	if kind in ["zone", "pile"] or (kind == "crew" and CrewShape.is_sheltered(thing)):
		return ""
	# The largest slag that a shield may have to keep away.
	var covered := 0
	for zone: Dictionary in snapshot.zones:
		# A shield is hit by what comes down on it, and other things by the blast.
		var reach: int = zone.radius + (thing.radius if kind == "shield" else FallForecast.worst_blast(zone, snapshot) + size)
		var at := Vector2(thing.x, thing.y)
		if FallForecast.nearest(zone, at).distance_to(at) <= reach:
			if kind == "shield" or _cover_for(snapshot, thing, 0).is_empty():
				return tr("accessibility.danger." + kind)
			covered = maxi(covered, FallForecast.worst_size(zone, snapshot))
	return _cover(snapshot, thing, covered) if covered > 0 else ""


## Says that a shield covers this, and what slag of this size would cost the shield.
func _cover(snapshot: Dictionary, thing: Dictionary, size: int) -> String:
	var shield := _cover_for(snapshot, thing, size)
	var damage := UpgradeParts.shield_blast_damage(snapshot, shield.id) * size
	if damage == 0:
		return tr("accessibility.danger.covered")
	if damage >= shield.health:
		return tr("accessibility.danger.covered_but_weak").format({"health": shield.health})
	var is_worst: bool = FallForecast.hides_a_huge_one(snapshot) or snapshot.zones.any(FallForecast.is_unknown)
	return tr("weather.dust_storm.covered" if is_worst else "accessibility.danger.covered_at_a_cost").format({"damage": damage})


## The working shield over this that has to stop a blast of this size: the one with the most health
## left afterwards. Nothing when there is none.
func _cover_for(snapshot: Dictionary, thing: Dictionary, size: int) -> Dictionary:
	var best := {}
	var most := -INF
	for shield: Dictionary in snapshot.shields:
		if shield.health > 0 and shield.ready_at_step <= snapshot.step and _distance(shield, thing) <= shield.radius:
			var left: int = shield.health - UpgradeParts.shield_blast_damage(snapshot, shield.id) * size
			if left > most:
				best = shield
				most = left
	return best


func _distance(from: Dictionary, to: Dictionary) -> float:
	return Vector2(to.x - from.x, to.y - from.y).length()


## A time rounded up, so that the words do not change all the time.
static func seconds(steps: int, steps_per_second: int) -> int:
	return ceili(float(steps) / steps_per_second / ROUND_TO) * ROUND_TO
