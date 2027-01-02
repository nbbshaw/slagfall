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
	Lessons.BUILD_GUN: 5.0,
	# Soon, because the machines are on their way already.
	Lessons.MEET_MACHINES: 2.0,
	Lessons.SEND_RIGS: 2.0,
	Lessons.MARCH: 2.0,
	Lessons.DRILL: 5.0,
	Lessons.BELTS: 5.0,
	Lessons.POWDER: 2.0,
	Lessons.CHARGE: 5.0,
	Lessons.LEVEL: 5.0,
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
## The words for a player who has chosen a crew that can go for a charge.
const CHARGE_WORDS := "hints.charge"
## The goods that the words about the supply line name.
const DUG := "sulphur"
const MADE := "powder"
const SHIELD_RULES := "res://data/shields.json"
const WAVE_RULES := "res://data/waves.json"

## Seconds that a moved shield needs before it works again. Read once from the game's rules.
static var _setup_seconds := -1.0
## The fall of the first wave, also read once.
static var _first_wave := -1


## The one lesson that fits now, or an empty Dictionary. It has the `lesson`, the key of its
## `words` with their `blanks`, and the thing on the map to `mark`, if there is one. Some also have
## the keys of sentences that say `why`, the most important first, for where there is room.
## `in_sight` says whether a pile can be tapped where it is on the screen now. `over` has the lessons
## that the player has heard often enough for now.
static func lesson(snapshot: Dictionary, chosen_crew: int, in_sight: Callable, steps_per_second: int,
		over: Array[String] = []) -> Dictionary:
	if snapshot.is_empty() or snapshot.outcome != null:
		return {}
	# These need no crew, so they also help when every crew is down.
	if snapshot.phase == "warning":
		var march := _march(snapshot)
		if not march.is_empty():
			return march
	if snapshot.phase == "warning" and snapshot.fall == BEACON_FALL:
		return _beacon(snapshot)
	if snapshot.phase == "warning" and snapshot.fall == MOVE_SHIELD_FALL:
		return _move_shield(snapshot, chosen_crew, steps_per_second)
	if not snapshot.crews.any(_is_up):
		return {}
	var fitting: Array[Dictionary] = []
	match snapshot.phase:
		"calm":
			fitting = [_send_rigs(snapshot), _meet_machines(snapshot), _gather(snapshot, chosen_crew, in_sight), _build_gun(snapshot),
					_repair(snapshot, chosen_crew), _level(snapshot, over), _belts(snapshot), _powder(snapshot),
					_charge(snapshot, chosen_crew), _drill(snapshot, in_sight)]
		"warning":
			fitting = [_shelter(snapshot, chosen_crew)]
		"salvage":
			fitting = [_send_rigs(snapshot), _meet_machines(snapshot), _hot_slag(snapshot, in_sight), _build_gun(snapshot),
					_powder(snapshot), _charge(snapshot, chosen_crew)]
	for hint in fitting:
		if not hint.is_empty():
			return hint
	return {}


static func is_gun_kind(snapshot: Dictionary, called: String) -> bool:
	return snapshot.get("buildings", {}).get("kinds", []).any(func(kind: Dictionary) -> bool:
		return kind.kind == called and kind.has("reach"))


## The first kind of gun that can be paid for, or nothing.
static func affordable_gun(snapshot: Dictionary) -> String:
	for kind: Dictionary in snapshot.get("buildings", {}).get("kinds", []):
		if kind.has("reach") and kind.price.metal <= snapshot.metal and kind.price.rare_metal <= snapshot.rare_metal:
			return kind.kind
	return ""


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
	var hint := _hint(Lessons.SHELTER, "hints.shelter.choose", {"crew": outside[0].name}, snapshot.pad)
	for crew: Dictionary in outside:
		if crew.id == chosen_crew:
			hint = _hint(Lessons.SHELTER, "hints.shelter", {"crew": crew.name}, snapshot.pad)
	hint.why = ["hints.shelter.safe", "hints.shelter.heals"]
	hint.blanks.rate = ShelterWords.heal_per_second()
	return hint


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


## Once a wave is known for the next calm, for a player without a gun. Also without the metal for
## one, because there is still time to gather it.
static func _build_gun(snapshot: Dictionary) -> Dictionary:
	if Lessons.knows(Lessons.BUILD_GUN) or not _comes_next_calm(snapshot):
		return {}
	var buildings: Dictionary = snapshot.get("buildings", {"kinds": [], "placed": []})
	if (not buildings.kinds.any(func(kind: Dictionary) -> bool: return kind.has("reach"))
			or buildings.placed.any(GunWords.is_gun)):
		return {}
	return _hint(Lessons.BUILD_GUN, "hints.build_gun", {}, {})


## While machines walk, for a player who never sent a guard rig. At the outpost, rigs shoot at them
## without an order.
static func _send_rigs(snapshot: Dictionary) -> Dictionary:
	var here: Variant = snapshot.get("waves", {}).get("here")
	if (Lessons.knows(Lessons.SEND_RIGS) or here == null or here.left == 0
			or snapshot.get("fighters", {}).get("all", []).is_empty()
			or snapshot.waves.enemies.any(func(enemy: Dictionary) -> bool: return enemy.at_pad)):
		return {}
	var hint := _hint(Lessons.SEND_RIGS, "hints.send_rigs", {}, {})
	hint.why = ["hints.send_rigs.shoot"]
	return hint


## While machines walk and nothing will stop them. Only without slag in the air, because nobody
## is called out of the shelter. Once one is at the outpost, the message about waves says what to do.
static func _meet_machines(snapshot: Dictionary) -> Dictionary:
	var here: Variant = snapshot.get("waves", {}).get("here")
	if Lessons.knows(Lessons.MEET_MACHINES) or here == null or here.left == 0 or _is_path_defended(snapshot, here.route):
		return {}
	if snapshot.waves.enemies.any(func(enemy: Dictionary) -> bool: return enemy.at_pad):
		return {}
	return _hint(Lessons.MEET_MACHINES, "hints.meet_machines", {}, {})


## Before the slag of the first fall that a wave marches through.
static func _march(snapshot: Dictionary) -> Dictionary:
	var here: Variant = snapshot.get("waves", {}).get("here")
	if Lessons.knows(Lessons.MARCH) or here == null or here.timing != "through_the_fall":
		return {}
	return _hint(Lessons.MARCH, "hints.march", {}, {})


## Before a supply line, because without the crew of a level later waves are hard to beat. But a first
## gun comes before it.
static func _level(snapshot: Dictionary, over: Array[String]) -> Dictionary:
	if Lessons.knows(Lessons.LEVEL) or Lessons.LEVEL in over or not snapshot.has("levels"):
		return {}
	var next: Variant = snapshot.levels.next
	if (snapshot.levels.level > 1 or next == null or snapshot.metal < next.metal_cost
			or snapshot.rare_metal < next.rare_metal_cost):
		return {}
	if snapshot.has("waves") and (snapshot.waves.here != null
			or not snapshot.get("buildings", {}).get("placed", []).any(GunWords.is_gun) and not _is_first_wave_over(snapshot)):
		return {}
	var hint := _hint(Lessons.LEVEL, "hints.level", {}, {})
	hint.why = ["hints.level.crew"]
	if snapshot.has("fighters") and LevelWords._rigs_at(snapshot.levels.level + 1) > snapshot.fighters.most:
		hint.why.append_array(["hints.level.rigs", "hints.level.waves.both"])
	else:
		hint.why.append("hints.level.waves")
	return hint


## In a calm without machines, for a player who can pay for a drill and a workshop at once.
static func _drill(snapshot: Dictionary, in_sight: Callable) -> Dictionary:
	if Lessons.knows(Lessons.DRILL) or not snapshot.has("chains") or snapshot.chains.works.size() > 0:
		return {}
	var waves: Dictionary = snapshot.get("waves", {"here": null, "coming": null})
	if waves.here != null or _comes_next_calm(snapshot):
		return {}
	# A supply line before any gun costs runs. But nobody has to build a gun to hear of it.
	if snapshot.has("waves") and not _has_gun_ready(snapshot) and not _is_first_wave_over(snapshot):
		return {}
	var drill := _maker(snapshot, DUG)
	var workshop := _maker(snapshot, MADE)
	if (drill.is_empty() or workshop.is_empty() or snapshot.metal < drill.price.metal + workshop.price.metal
			or snapshot.rare_metal < drill.price.rare_metal + workshop.price.rare_metal):
		return {}
	var free := func(deposit: Dictionary) -> bool:
		return deposit.goods == DUG and deposit.building == null and deposit.left > 0
	var deposit := _nearest(snapshot.chains.deposits, free, in_sight, snapshot.pad)
	if deposit.is_empty():
		return {}
	return _hint(Lessons.DRILL, "hints.drill" if in_sight.call(deposit) else "hints.drill.find", {}, deposit)


## One belt at a time, in the order the goods go.
static func _belts(snapshot: Dictionary) -> Dictionary:
	if Lessons.knows(Lessons.BELTS) or not snapshot.has("chains") or snapshot.metal == 0:
		return {}
	var drills := _workers(snapshot, DUG)
	var workshops := _workers(snapshot, MADE)
	if drills.is_empty() or workshops.is_empty():
		return {}
	var belts: Array = snapshot.chains.belts
	if not belts.any(func(belt: Dictionary) -> bool: return belt.from in drills and belt.to in workshops):
		return _hint(Lessons.BELTS, "hints.belts.to_workshop", {}, {})
	if not belts.any(func(belt: Dictionary) -> bool: return belt.from in workshops and belt.to == null):
		return _hint(Lessons.BELTS, "hints.belts.to_outpost", {}, {})
	return {}


## What powder does for guns, once there is some. What it does for crews comes with `_charge`.
static func _powder(snapshot: Dictionary) -> Dictionary:
	if Lessons.knows(Lessons.POWDER) or not snapshot.has("chains"):
		return {}
	var gun := ChargeWords.gun_with_powder(snapshot)
	if gun.is_empty() or not snapshot.chains.pad.any(func(stock: Dictionary) -> bool: return stock.goods == MADE and stock.count > 0):
		return {}
	var hint := _hint(Lessons.POWDER, "hints.powder", {"times": GunWords.times(gun)}, {})
	hint.why = ["hints.powder.does"]
	return hint


## How to get a charge, once there is enough powder besides what the guns need.
static func _charge(snapshot: Dictionary, chosen_crew: int) -> Dictionary:
	if Lessons.knows(Lessons.CHARGE) or not snapshot.has("charges"):
		return {}
	var charges: Dictionary = snapshot.charges
	if ChargeWords.held(null, snapshot) < ChargeWords.guns_need(snapshot) + charges.goods_each:
		return {}
	var can_go: Array = snapshot.crews.filter(func(crew: Dictionary) -> bool:
		return _is_up(crew) and crew.id not in charges.crews and crew.get("food", "") != "resting")
	if can_go.is_empty():
		return {}
	var chosen := can_go.any(func(crew: Dictionary) -> bool: return crew.id == chosen_crew)
	var hint := _hint(Lessons.CHARGE, CHARGE_WORDS if chosen else "hints.charge.choose",
			{"times": charges.gather_times, "rare": charges.least_rare_metal}, {})
	hint.why = ["hints.charge.does", "hints.charge.rich"]
	return hint


## The kind of building that makes these goods, or nothing.
static func _maker(snapshot: Dictionary, goods: String) -> Dictionary:
	for kind: Dictionary in snapshot.get("buildings", {}).get("kinds", []):
		if kind.get("makes") == goods:
			return kind
	return {}


static func drill_kind(snapshot: Dictionary) -> String:
	return _maker(snapshot, DUG).get("kind", "")


## The ids of the buildings that make these goods.
static func _workers(snapshot: Dictionary, goods: String) -> Array:
	return snapshot.chains.works.filter(func(work: Dictionary) -> bool: return work.makes == goods).map(
			func(work: Dictionary) -> int: return work.building)


static func _comes_next_calm(snapshot: Dictionary) -> bool:
	var coming: Variant = snapshot.get("waves", {}).get("coming")
	return coming != null and coming.timing == "in_calm" and coming.fall == snapshot.fall + 1


## Whether a gun that shoots, a guard rig, or a crew that fights reaches the way a wave walks. What is about
## to do so counts as well: a crew on its way there, or at work on a gun.
static func _is_path_defended(snapshot: Dictionary, route: Array) -> bool:
	for crew: Dictionary in snapshot.crews:
		if not _is_up(crew):
			continue
		if crew.task in ["set_up_building", "move_building"]:
			return true
		if (crew.task in ["idle", "move"]
				and _reaches(snapshot, route, Vector2(crew.target_x, crew.target_y), snapshot.waves.reach)):
			return true
	var rigs: Dictionary = snapshot.get("fighters", {"all": []})
	for rig: Dictionary in rigs.all:
		if _reaches(snapshot, route, Vector2(rig.target_x, rig.target_y), rigs.reach):
			return true
	var buildings: Dictionary = snapshot.get("buildings", {"kinds": [], "placed": []})
	for gun: Dictionary in buildings.placed:
		if _is_gun_ready(gun):
			for kind: Dictionary in buildings.kinds:
				if kind.kind == gun.kind and _reaches(snapshot, route, Vector2(gun.x, gun.y), gun.get("reach", kind.reach)):
					return true
	return false


static func _is_gun_ready(building: Dictionary) -> bool:
	return (GunWords.is_gun(building) and building.health > 0 and building.setup_steps_left == 0
			and building.carried_by == null)


static func _has_gun_ready(snapshot: Dictionary) -> bool:
	return snapshot.get("buildings", {}).get("placed", []).any(_is_gun_ready)


## While no wave is here. One that was not beaten would still be.
static func _is_first_wave_over(snapshot: Dictionary) -> bool:
	if _first_wave < 0:
		var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(WAVE_RULES))
		_first_wave = rules.first_fall
	var coming: Variant = snapshot.waves.coming
	return snapshot.fall >= _first_wave and (coming == null or coming.fall > _first_wave)


## Whether something at `from` reaches the route before the edge of the outpost, where it ends.
static func _reaches(snapshot: Dictionary, route: Array, from: Vector2, reach: int) -> bool:
	var end := maxf(WaveRoute.length_of(route) - snapshot.pad.radius, 0.0)
	var way := minf(WaveRoute.way_to(route, from), end)
	return WaveRoute.at(route, way).distance_to(from) <= reach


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
	return _nearest(snapshot.piles, fits, in_sight, snapshot.pad)


static func _nearest(things: Array, fits: Callable, in_sight: Callable, pad: Dictionary) -> Dictionary:
	var fitting := things.filter(fits)
	var seen := fitting.filter(in_sight)
	var nearest := {}
	for thing: Dictionary in fitting if seen.is_empty() else seen:
		if nearest.is_empty() or _distance(thing, pad) < _distance(nearest, pad):
			nearest = thing
	return nearest


static func _distance(from: Dictionary, to: Dictionary) -> float:
	return Vector2(to.x - from.x, to.y - from.y).length()
