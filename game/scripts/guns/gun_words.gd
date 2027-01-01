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


## On the switch for powder, in two lines.
static func switch(goods: String, on: bool) -> String:
	return _tr("guns.load").format({"goods": goods.left(1).to_upper() + goods.substr(1), "state": _tr("guns.load.on" if on else "guns.load.off")})


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
