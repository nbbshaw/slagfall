class_name GunWords
## What the game says about guns, which are buildings that a crew sets up and can move.


## Whether a building from the snapshot is a gun.
static func is_gun(building: Dictionary) -> bool:
	return building.has("setup_steps_left")


## Whether setting up comes next for a building. Whoever carries a gun does it anyway. A damaged gun shoots as well as a whole one, so
## only a broken one is repaired first.
static func wants_set_up(building: Dictionary) -> bool:
	return is_gun(building) and building.health > 0 and building.setup_steps_left > 0 and building.carried_by == null


## Added to what is said about a place for a gun, or nothing for any other kind.
static func about(kind: Dictionary, moves: bool) -> String:
	if not kind.has("reach"):
		return ""
	return " " + _tr("guns.about_move" if moves else "guns.about").format({
			"metres": roundi(kind.reach / Ground.UNITS_PER_METRE), "seconds": kind.setup_seconds})


## How far a gun is from shooting, or nothing for any other building. `crews` knows who carries it.
static func state(gun: Dictionary, crews: Array, steps_per_second: int) -> String:
	if not is_gun(gun) or gun.health == 0:
		return ""
	if gun.carried_by != null:
		for crew: Dictionary in crews:
			if crew.id == gun.carried_by:
				return " " + _tr("guns.state.carried").format({"crew": crew.name})
	if gun.setup_steps_left > 0:
		return " " + _tr("guns.state.not_set_up").format(
				{"seconds": MapTargets.seconds(gun.setup_steps_left, steps_per_second)})
	if gun.has("nest"):
		return " " + _tr("guns.state.at_nest")
	return " " + _tr("guns.state.shooting" if gun.target != null else "guns.state.ready")


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
