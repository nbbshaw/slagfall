class_name GunWords
## What the game says about guns, which are buildings that a crew sets up and can move.


## Whether a building from the snapshot is a gun.
static func is_gun(building: Dictionary) -> bool:
	return building.has("setup_steps_left")


## Whether a gun hits harder now, because it has loaded with powder.
static func is_loaded(gun: Dictionary) -> bool:
	return gun.get("powder", {}).get("loaded", false)


## Whether setting up comes next for a building. Whoever carries a gun does it anyway. A damaged gun shoots as well as a whole one, so
## only a broken one is repaired first.
static func wants_set_up(building: Dictionary) -> bool:
	return is_gun(building) and building.health > 0 and building.setup_steps_left > 0 and building.carried_by == null


## Added to what is said about a place for a gun, or nothing for any other kind.
## `nests` says whether there are nests of the hive, which guns shoot at too.
static func about(kind: Dictionary, moves: bool, nests := false) -> String:
	if not kind.has("reach"):
		return ""
	return " " + _tr(("guns.about_move" if moves else "guns.about") + (".nests" if nests else "")).format({
			"metres": roundi(kind.reach / Ground.UNITS_PER_METRE), "seconds": kind.setup_seconds})


## That a gun could hit nothing from a place, as far as anybody knows, or nothing if it could. Where
## only the hive attacks, that is when no known nest is in reach. It is said first, because large
## text can push the end out of view.
static func out_of_reach(kind: Dictionary, spot: Dictionary, snapshot: Dictionary) -> String:
	if not kind.has("reach") or spot.is_empty() or spot.refused != null or not (snapshot.has("waves") or snapshot.has("hive")):
		return ""
	var place := Vector2(spot.x, spot.y)
	var nests: Array = snapshot.get("hive", {}).get("nests", [])
	var left := nests.filter(func(nest: Dictionary) -> bool: return nest.health > 0)
	if left.any(func(nest: Dictionary) -> bool: return place.distance_to(Vector2(nest.x, nest.y)) <= kind.reach):
		return ""
	var key := "guns.no_nest"
	if snapshot.has("waves"):
		var waves := [snapshot.waves.here, snapshot.waves.coming].filter(func(wave: Variant) -> bool: return wave != null)
		if waves.is_empty() or waves.any(func(wave: Dictionary) -> bool:
				return WaveRoute.distance_to(wave.route, place, snapshot.pad.radius) <= kind.reach):
			return ""
		key = "guns.path_out_of_reach"
	elif left.is_empty() and not nests.is_empty():
		return ""
	return _tr(key).format({"metres": roundi(kind.reach / Ground.UNITS_PER_METRE)}) + " "


## How far a gun is from shooting, or nothing for any other building. `crews` knows who carries it,
## and `kind` how hard it hits with powder.
static func state(gun: Dictionary, crews: Array, steps_per_second: int, kind := {}) -> String:
	if not is_gun(gun) or gun.health == 0:
		return ""
	if gun.carried_by != null:
		for crew: Dictionary in crews:
			if crew.id == gun.carried_by:
				return " " + _tr("guns.state.carried").format({"crew": crew.name})
	if gun.setup_steps_left > 0:
		return " " + _tr("guns.state.not_set_up").format(
				{"seconds": MapTargets.seconds(gun.setup_steps_left, steps_per_second)})
	var words := "guns.state.at_nest" if gun.has("nest") else "guns.state.shooting" if gun.target != null else "guns.state.ready"
	return " " + _tr(words) + (" " + _tr("guns.state.loaded").format({"times": times(kind)}) if is_loaded(gun) else "")


## How many times as hard a gun hits with powder, such as "2" or "1.5".
static func times(kind: Dictionary) -> String:
	return str(snappedf(float(kind.powder.damage_per_second) / kind.damage_per_second, 0.1)).trim_suffix(".0")


## What a gun will do with powder when the next wave sets off. Nothing is said of one that needs a crew
## first, to keep that short.
static func loading(gun: Dictionary, kind: Dictionary) -> String:
	if not gun.has("powder") or gun.powder.loaded or not gun.powder.on or gun.health < gun.max_health or gun.setup_steps_left > 0:
		return ""
	return " " + _tr("guns.loads").format({"count": kind.powder.goods_each, "goods": ChainWords.goods(kind.powder.goods), "times": times(kind)})


## The same in a word or two for the map: whether the gun is loaded, or will be when a wave sets off.
## While its shots bounce off a roof, it says that instead, because it explains more.
## Nothing for one that a crew has to see to first.
static func load_mark(gun: Dictionary, snapshot: Dictionary) -> String:
	if not _could_load(gun):
		return ""
	if _hits_roof(gun, snapshot):
		return _tr("guns.map.hits_roof")
	if gun.powder.loaded:
		return _tr("guns.map.loaded")
	var powder := _powder_for(gun, snapshot)
	if not gun.powder.on:
		return _tr("guns.map.off").format({"goods": ChainWords.capital(ChainWords.goods(powder.goods))})
	var wanted := 0
	for other: Dictionary in snapshot.buildings.placed:
		if _could_load(other) and other.powder.on and not other.powder.loaded and not other.powder.get("missed", false):
			wanted += _powder_for(other, snapshot).goods_each
	var count := 0
	for stock: Dictionary in snapshot.chains.pad:
		if stock.goods == powder.goods:
			count = stock.count
	if count < powder.goods_each:
		return _tr("chains.map.lacks").format({"goods": ChainWords.goods(powder.goods)})
	if gun.powder.get("missed", false):
		return _tr("guns.map.next_wave")
	# The simulation gives it to the guns nearest to the path first.
	return _tr("guns.map.loads" if count >= wanted else "guns.map.may_load")


## Guns shoot at a roofback only when nothing else is left.
static func _hits_roof(gun: Dictionary, snapshot: Dictionary) -> bool:
	return gun.get("target") != null and snapshot.get("waves", {}).get("enemies", []).any(func(enemy: Dictionary) -> bool:
		return enemy.id == gun.target and enemy.kind == "roofback" and not enemy.get("roof_dropped", false))


static func _could_load(gun: Dictionary) -> bool:
	return gun.has("powder") and gun.health > 0 and gun.setup_steps_left == 0


static func _powder_for(gun: Dictionary, snapshot: Dictionary) -> Dictionary:
	for kind: Dictionary in snapshot.buildings.kinds:
		if kind.kind == gun.kind:
			return kind.powder
	return {}


## Over a gun in the moment it loads. `building` is its id, and `buildings` is that part of the snapshot.
static func just_loaded(building: int, count: int, buildings: Dictionary) -> String:
	for gun: Dictionary in buildings.placed:
		for kind: Dictionary in buildings.kinds:
			if gun.id == building and kind.kind == gun.kind:
				return _tr("guns.map.just_loaded").format(
						{"count": count, "goods": ChainWords.goods(kind.powder.goods), "times": times(kind)})
	return ""


## On the switch for powder, in two lines.
static func switch(goods: String, on: bool) -> String:
	return _tr("guns.load").format({"goods": ChainWords.capital(goods), "state": _tr("guns.load.on" if on else "guns.load.off")})


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
