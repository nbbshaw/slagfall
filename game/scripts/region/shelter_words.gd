class_name ShelterWords
extends RefCounted
## Says what the shelter does for crews. It keeps off all slag, also slag that hits the outpost,
## but only once a crew is inside. A working shield does that too, but only the shelter heals.

const RULES := "res://data/crews.json"

## Health that a crew in the shelter gets back each second. Read once from the game's rules.
static var _heal_per_second := 0


static func heal_per_second() -> int:
	if _heal_per_second == 0:
		var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(RULES))
		_heal_per_second = int(rules.heal_per_second)
	return _heal_per_second


## Whether this crew is inside and gets health back.
static func is_healing(crew: Dictionary) -> bool:
	return CrewShape.is_sheltered(crew) and crew.health < crew.max_health


## The crews that an order has sent to the shelter. `before` and `after` are the crews of a
## snapshot on both sides of it.
static func sent_in(before: Array, after: Array) -> Array:
	return after.filter(func(crew: Dictionary) -> bool:
		return crew.task == "shelter" and crew.health > 0 and before.any(
				func(was: Dictionary) -> bool: return was.id == crew.id and was.task != "shelter"))


## What the shelter does for these crews, in words.
static func for_crews(crews: Array) -> String:
	return str(TranslationServer.translate_plural("screen.shelter.does", "screen.shelter.does.many", crews.size())).format({
			"crews": Orders.names_of(crews.map(func(crew: Dictionary) -> String: return crew.name)),
			"rate": heal_per_second()})
