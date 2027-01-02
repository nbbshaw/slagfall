class_name GatherChoice
extends RefCounted
## Which crew best goes to which slag, for a player who does not pick it on the map: the most rare
## metal that somebody reaches before it cools, or else the closest metal. It only advises. The
## simulation says what a crew gathers.

const CREW_RULES := "res://data/crews.json"
## A crew that comes this late, in seconds before the slag cools, gets next to nothing more.
const LEAST_TIME := 3.0

## How far a crew walks in a second. Read once from the game's rules.
static var _speed := 0.0


## The `crew`, the `pile` and whether it `is_hot`, so that hurry helps. Nothing if there is none.
## Slag that others go to already comes last. Those in `together` do not count as others.
static func best(crews: Array, snapshot: Dictionary, steps_per_second: int, together: Array = []) -> Dictionary:
	var found := {}
	for crew: Dictionary in crews:
		var others: Array = snapshot.crews.filter(func(other: Dictionary) -> bool: return (
				other.id != crew.id and other.id not in together and other.health > 0 and other.task == "gather"))
		for pile: Dictionary in snapshot.piles:
			var seconds: float = 0.0 if pile.cools_at_step == null else (pile.cools_at_step - snapshot.step) / float(steps_per_second)
			var one := {"crew": crew, "pile": pile, "is_hot": _is_in_time(crew, pile, seconds),
					"is_taken": others.any(func(other: Dictionary) -> bool: return _away(
							{"x": other.target_x, "y": other.target_y}, pile) <= Orders.SAME_PLACE),
					"away": _away(crew, pile)}
			if found.is_empty() or _is_better(one, found):
				found = one
	return found


## Who goes, and for what.
static func words(names: Array, chosen: Dictionary, snapshot: Dictionary) -> String:
	var pile: Dictionary = chosen.pile
	var key := "screen.crew.sent.gather"
	var charges: Dictionary = snapshot.get("charges", {})
	if pile.rare_metal > 0:
		key += "_rare"
		if chosen.crew.id in charges.get("crews", []) and pile.rare_metal >= charges.least_rare_metal:
			key = "screen.crew.sent.gather_charged"
	return str(TranslationServer.translate(key)).format(
			{"crew": Orders.names_of(names), "rare": pile.rare_metal, "times": charges.get("gather_times", 1)})


static func _is_better(one: Dictionary, than: Dictionary) -> bool:
	if one.is_taken != than.is_taken:
		return than.is_taken
	if one.is_hot != than.is_hot:
		return one.is_hot
	if one.is_hot and one.pile.rare_metal != than.pile.rare_metal:
		return one.pile.rare_metal > than.pile.rare_metal
	return one.away < than.away


## Whether a crew saves rare metal that cooling would take.
static func _is_in_time(crew: Dictionary, pile: Dictionary, seconds: float) -> bool:
	if pile.cools_at_step == null or pile.rare_metal <= pile.rare_metal_after_cooling:
		return false
	if _speed == 0.0:
		_speed = JSON.parse_string(FileAccess.get_file_as_string(CREW_RULES)).speed_per_second
	return _away(crew, pile) / _speed + LEAST_TIME <= seconds


static func _away(one: Dictionary, other: Dictionary) -> float:
	return Vector2(one.x - other.x, one.y - other.y).length()
