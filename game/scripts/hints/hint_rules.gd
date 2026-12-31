class_name HintRules
## Works out which hint fits the moment, from the snapshot alone. Changes nothing.
##
## Hints say how to do something, never what is wise: whether to stay out in later falls, and
## what to spend rare metal on, is for the player to find out.

## Seconds that a player gets to find out alone, before words come.
const PATIENCE: Dictionary[String, float] = {
	Lessons.GATHER: 5.0,
	# A warning may last only 30 seconds, and a crew far out needs about 20 to walk home.
	Lessons.SHELTER: 5.0,
	Lessons.HOT_SLAG: 5.0,
	Lessons.REPAIR: 20.0,
	# Soon, because the hint ends while a move can still finish.
	Lessons.MOVE_SHIELD: 3.0,
	Lessons.BEACON: 5.0,
}
## The step of heat of slag that has just landed, which is drawn white.
const WHITE_HOT := 3
## The first with a hint about the beacon. It waits for a warning, because only the forecast shows
## which slag a beacon would call.
const BEACON_FALL := 3
## By this fall a player knows how to repair and to shelter, and can take in one more thing.
const MOVE_SHIELD_FALL := 4
## Seconds to move a shield in, on top of the time that it needs to set up.
const TIME_TO_MOVE := 5.0
## The words for a player who has only the Repair shield button left to press.
const REPAIR_WORDS := "hints.repair"
## The words for a player who has to let go of a crew first.
const LET_GO_WORDS := "hints.move_shield.let_go"
## The same after an order, when the first press only chooses the crew anew.
const LET_GO_TWICE_WORDS := "hints.move_shield.let_go_twice"
const SHIELD_RULES := "res://data/shields.json"

## Seconds that a moved shield needs before it works again. Read once from the game's rules.
static var _setup_seconds := -1.0


## The one lesson that fits now, or an empty Dictionary. It has the `lesson`, the key of its
## `words` with their `blanks`, and the thing on the map to `mark`, if there is one.
## `in_sight` says whether a pile can be tapped where it is on the screen now.
static func lesson(snapshot: Dictionary, chosen_crew: int, in_sight: Callable, steps_per_second: int) -> Dictionary:
	if snapshot.is_empty() or snapshot.outcome != null:
		return {}
	# These need no crew, so they also help when every crew is down.
	if snapshot.phase == "warning" and snapshot.fall == BEACON_FALL:
		return _beacon(snapshot)
	if snapshot.phase == "warning" and snapshot.fall == MOVE_SHIELD_FALL:
		return _move_shield(snapshot, chosen_crew, steps_per_second)
	if not snapshot.crews.any(_is_up):
		return {}
	match snapshot.phase:
		"calm":
			var gather := _gather(snapshot, chosen_crew, in_sight)
			return gather if not gather.is_empty() else _repair(snapshot, chosen_crew)
		"warning":
			return _shelter(snapshot, chosen_crew)
		"salvage":
			return _hot_slag(snapshot, in_sight)
	return {}


## Whether a new shield can be paid for, at a time when there is peace to think about it.
static func can_buy_shield(snapshot: Dictionary) -> bool:
	return (snapshot.outcome == null and snapshot.phase in ["calm", "salvage"]
			and snapshot.metal >= snapshot.shield_metal_cost
			and snapshot.rare_metal >= snapshot.shield_rare_metal_cost)


## The first crew that can be treated and paid for, or 0.
static func treatable_crew(snapshot: Dictionary) -> int:
	if snapshot.outcome == null and snapshot.rare_metal >= snapshot.treatment_cost:
		for crew: Dictionary in snapshot.crews:
			if crew.can_be_treated:
				return crew.id
	return 0


## Whether this is a calm after the first in which no crew has anything to do.
static func is_idle(snapshot: Dictionary) -> bool:
	return (snapshot.outcome == null and snapshot.phase == "calm" and snapshot.fall > 1
			and snapshot.crews.all(func(crew: Dictionary) -> bool:
				return crew.health == 0 or crew.task == "idle" or CrewShape.is_sheltered(crew)))


static func _gather(snapshot: Dictionary, chosen_crew: int, in_sight: Callable) -> Dictionary:
	if Lessons.knows(Lessons.GATHER):
		return {}
	var pile := _nearest_pile(snapshot, func(pile: Dictionary) -> bool: return pile.metal + pile.rare_metal > 0, in_sight)
	if pile.is_empty():
		return {}
	if not in_sight.call(pile):
		return _hint(Lessons.GATHER, "hints.gather.find", {}, pile)
	return _hint(Lessons.GATHER, "hints.gather" if chosen_crew != 0 else "hints.gather.choose", {}, pile)


## Only in the first warning. Later, staying out is a gamble that players decide on alone.
static func _shelter(snapshot: Dictionary, chosen_crew: int) -> Dictionary:
	if Lessons.knows(Lessons.SHELTER) or snapshot.fall > 1:
		return {}
	var outside: Array = snapshot.crews.filter(func(crew: Dictionary) -> bool:
		return _is_up(crew) and crew.task != "shelter" and not _is_shielded(snapshot, crew))
	if outside.is_empty():
		return {}
	for crew: Dictionary in outside:
		if crew.id == chosen_crew:
			return _hint(Lessons.SHELTER, "hints.shelter", {"crew": crew.name}, snapshot.pad)
	return _hint(Lessons.SHELTER, "hints.shelter.choose", {"crew": outside[0].name}, snapshot.pad)


## Says how, and never where to: reading the forecast is up to the player. With a crew chosen,
## a tap on a shield orders a repair instead, so the player lets go of that crew first. This
## waits while that crew is out in the open, because it may still need an order.
static func _move_shield(snapshot: Dictionary, chosen_crew: int, steps_per_second: int) -> Dictionary:
	var seconds_left := float(snapshot.phase_ends_at_step - snapshot.step) / steps_per_second
	if Lessons.knows(Lessons.MOVE_SHIELD) or seconds_left < setup_seconds() + TIME_TO_MOVE:
		return {}
	for shield: Dictionary in snapshot.shields:
		if _works(snapshot, shield):
			for crew: Dictionary in snapshot.crews:
				if crew.id == chosen_crew:
					var in_the_open: bool = _is_up(crew) and crew.task != "shelter" and not _is_shielded(snapshot, crew)
					return {} if in_the_open else _hint(Lessons.MOVE_SHIELD, LET_GO_WORDS, {"crew": crew.name}, {})
			return _hint(Lessons.MOVE_SHIELD, "hints.move_shield", {}, shield)
	return {}


## Only that there is a beacon, and never where it is of use. A crew under it or a pad beside it
## may be hurt, and its preview says so.
static func _beacon(snapshot: Dictionary) -> Dictionary:
	# Not in the snapshot while the feature is off.
	if (Lessons.knows(Lessons.BEACON) or not snapshot.has("beacon") or snapshot.beacon.standing != null
			or snapshot.metal < snapshot.beacon.metal_cost):
		return {}
	return _hint(Lessons.BEACON, "hints.beacon", {}, {})


static func setup_seconds() -> float:
	if _setup_seconds < 0.0:
		var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(SHIELD_RULES))
		_setup_seconds = rules.setup_seconds
	return _setup_seconds


static func _hot_slag(snapshot: Dictionary, in_sight: Callable) -> Dictionary:
	if Lessons.knows(Lessons.HOT_SLAG):
		return {}
	var pile := _nearest_pile(snapshot, func(pile: Dictionary) -> bool:
		return pile.heat == WHITE_HOT and pile.rare_metal > 0, in_sight)
	if pile.is_empty():
		return {}
	return _hint(Lessons.HOT_SLAG, "hints.hot_slag" if in_sight.call(pile) else "hints.hot_slag.find", {}, pile)


## Points at the button once a crew is chosen. The first shield stands on the pad, where a tap
## sends the crew to shelter instead.
static func _repair(snapshot: Dictionary, chosen_crew: int) -> Dictionary:
	if Lessons.knows(Lessons.REPAIR) or snapshot.metal == 0:
		return {}
	for shield: Dictionary in snapshot.shields:
		if shield.health < shield.max_health:
			if snapshot.crews.any(func(crew: Dictionary) -> bool: return crew.id == chosen_crew and _is_up(crew)):
				return _hint(Lessons.REPAIR, REPAIR_WORDS, {}, {})
			return _hint(Lessons.REPAIR, "hints.repair.choose", {}, shield)
	return {}


static func _hint(lesson_name: String, words: String, blanks: Dictionary, mark: Dictionary) -> Dictionary:
	return {"lesson": lesson_name, "words": words, "blanks": blanks, "mark": mark}


static func _is_up(crew: Dictionary) -> bool:
	return crew.health > 0


static func _is_shielded(snapshot: Dictionary, crew: Dictionary) -> bool:
	return snapshot.shields.any(func(shield: Dictionary) -> bool:
		return _works(snapshot, shield) and _distance(shield, crew) <= shield.radius)


static func _works(snapshot: Dictionary, shield: Dictionary) -> bool:
	return shield.health > 0 and shield.ready_at_step <= snapshot.step


## Of the piles that `fits` accepts, the one closest to the pad. One in sight comes first,
## because metal under a button cannot be tapped.
static func _nearest_pile(snapshot: Dictionary, fits: Callable, in_sight: Callable) -> Dictionary:
	var piles: Array = snapshot.piles.filter(fits)
	var seen := piles.filter(in_sight)
	var nearest := {}
	for pile: Dictionary in piles if seen.is_empty() else seen:
		if (nearest.is_empty() or _distance(pile, snapshot.pad) < _distance(nearest, snapshot.pad)):
			nearest = pile
	return nearest


static func _distance(from: Dictionary, to: Dictionary) -> float:
	return Vector2(to.x - from.x, to.y - from.y).length()
