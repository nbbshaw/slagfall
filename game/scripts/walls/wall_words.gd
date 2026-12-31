class_name WallWords
## What the game says about slag walls, in whole sentences. `walls` is that part of the
## snapshot, and `side` one of its sides.


## The health that a wall keeps for the next fall. The rest crumbles in this calm, and work on
## the wall makes up for it, also while it is full.
static func lasting(side: Dictionary) -> int:
	return side.health - side.to_crumble


## A side for the list: all that `about` says, and what an order there costs.
static func with_price(side: Dictionary, walls: Dictionary) -> String:
	return about(side, walls) + (" %s." % price(side, walls) if lasting(side) < walls.max_health else "")


## What the next order uses. A crew stops by itself before a wall traps slag.
static func price(side: Dictionary, walls: Dictionary) -> String:
	if side.slag != null:
		return _tr("walls.from_slag")
	var goal: int = walls.max_health
	if side.would_trap_with != null and lasting(side) < walls.most_without_trap:
		goal = walls.most_without_trap
	return _tr("walls.from_store").format({"metal": ceili(float(goal - lasting(side)) / walls.health_per_metal)})


## The metal for a whole wall, if none of it stands yet.
static func most(walls: Dictionary) -> int:
	return ceili(float(walls.max_health) / walls.health_per_metal)


## A side: how its wall is, what it stops, and whether it traps slag.
static func about(side: Dictionary, walls: Dictionary) -> String:
	var key := "walls.stands"
	if side.health == 0:
		key = "walls.none"
	elif side.health >= walls.max_health:
		key = "walls.full"
	var lines: Array[String] = [_tr(key).format({"side": _tr("walls.side." + MapTargets.DIRECTIONS[side.side]),
			"health": side.health, "max_health": walls.max_health, "size": side.health / walls.damage_per_size,
			"full": walls.max_health / walls.damage_per_size})]
	if side.to_crumble > 0:
		lines.append(_tr("walls.will_crumble").format({"health": side.to_crumble}))
	if side.traps_with != null:
		lines.append(_tr("walls.traps").format({"extra": walls.trapped_sizes}))
	elif side.would_trap_with != null:
		lines.append(trap(walls))
	return " ".join(lines)


## What happens when this wall gets stronger than its limit.
static func trap(walls: Dictionary) -> String:
	return _tr("walls.would_trap").format({"health": walls.most_without_trap, "extra": walls.trapped_sizes})


## Whether an order now can only mean to go on past the limit.
static func next_order_traps(side: Dictionary, walls: Dictionary) -> bool:
	return side.would_trap_with != null and lasting(side) >= walls.most_without_trap and lasting(side) < walls.max_health


## Where most of the next slag is forecast. Nothing while nobody knows.
static func lean(walls: Dictionary) -> String:
	if walls.leans_to == null:
		return ""
	return _tr("walls.lean." + MapTargets.DIRECTIONS[walls.leans_to])


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
