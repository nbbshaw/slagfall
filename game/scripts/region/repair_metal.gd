class_name RepairMetal
extends RefCounted
## Says at once that a repair has too little metal to begin. The simulation takes the order, because
## metal may come in while the crew walks, and stops the crew once it is there if none did.

const BELT_RULES := "res://data/chains.json"


## In words, or nothing if there is enough for a start, and for the whole if more than one crew works on it, or if `command` is not a repair.
static func words(command: Dictionary, snapshot: Dictionary) -> String:
	var needs := _needs(command, snapshot)
	if needs.is_empty() or needs.steps <= 0:
		return ""
	if snapshot.metal >= needs.price:
		# One crew may begin, but more of them only run out of metal sooner.
		if snapshot.metal >= needs.steps * needs.price or _count_at_work(command, snapshot) < 2:
			return ""
		return str(TranslationServer.translate("screen.repair.too_little")).format(
				{"needs": needs.steps * needs.price, "metal": snapshot.metal})
	return str(TranslationServer.translate("screen.repair.no_metal")).format({"metal": needs.steps * needs.price})


## How many crews are at the same repair after an order, or on their way to it.
static func _count_at_work(command: Dictionary, snapshot: Dictionary) -> int:
	var one := _find(snapshot.get("crews", []), command.get("crew", 0))
	return snapshot.get("crews", []).filter(func(crew: Dictionary) -> bool: return (
			crew.health > 0 and crew.task == command.type
			and Vector2(crew.target_x - one.target_x, crew.target_y - one.target_y).length() <= Orders.SAME_PLACE)).size()


## The `price` of each step of a repair in metal, and how many `steps` are left. Nothing for what
## the snapshot does not know.
static func _needs(command: Dictionary, snapshot: Dictionary) -> Dictionary:
	match command.type:
		"repair_pad":
			return _by_health(snapshot.pad, snapshot)
		"repair_shield":
			return _by_health(_find(snapshot.shields, command.shield), snapshot)
		"repair_building":
			return _by_health(_find(snapshot.get("buildings", {}).get("placed", []), command.building), snapshot)
		"repair_truck":
			return _by_health(_find(snapshot.get("trucks", {}).get("placed", []), command.truck), snapshot)
		"repair_mender":
			var mender := _find(snapshot.get("menders", {}).get("all", []), command.mender)
			if not mender.is_empty():
				mender = mender.merged({"max_health": snapshot.menders.max_health})
			return _by_health(mender, snapshot)
		"repair_belt":
			var belt := _find(snapshot.get("chains", {}).get("belts", []), command.belt)
			if not belt.is_empty():
				var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(BELT_RULES))
				return {"price": int(rules.belts.mend_metal), "steps": belt.cuts.size()}
		"repair_road":
			if snapshot.has("roads"):
				var gap := RoadShape.gap_at(RoadShape.tile_at(Vector2i(command.x, command.y)), snapshot.roads.cut)
				return {"price": snapshot.roads.repair_metal_per_tile, "steps": gap.size()}
	return {}


static func _by_health(thing: Dictionary, snapshot: Dictionary) -> Dictionary:
	if thing.is_empty():
		return {}
	return {"price": snapshot.repair_metal_per_second,
			"steps": ceili(float(thing.max_health - thing.health) / snapshot.repair_health_per_second)}


static func _find(among: Array, id: int) -> Dictionary:
	for one: Dictionary in among:
		if one.id == id:
			return one
	return {}
