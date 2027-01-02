class_name BuildingWords
## What the game says about buildings, in whole sentences.


## The name of a kind. One without a name yet shows what the simulation calls it.
static func title(kind: String) -> String:
	var key := "buildings.kind." + kind
	var words := _tr(key)
	return kind.capitalize() if words == key else words


## For the button that chooses a kind.
static func offer(kind: Dictionary) -> String:
	var key := "buildings.offer" if kind.price.rare_metal == 0 else "buildings.offer_with_rare"
	if kind.has("usual_metal"):
		key = "buildings.offer.first"
	var words := _tr(key).format({"name": title(kind.kind), "width": kind.width, "depth": kind.depth,
			"metal": kind.price.metal, "rare": kind.price.rare_metal, "usual": kind.get("usual_metal", kind.price.metal)})
	var powers: int = kind.get("powers", 0)
	return words if powers == 0 else str(TranslationServer.translate_plural(
			"buildings.powers", "buildings.powers.many", powers)).format({"offer": words, "count": powers})


## For a generator while the shields have all the power they need. Nothing for another building.
static func not_needed(kind: Dictionary, snapshot: Dictionary) -> String:
	if kind.get("powers", 0) == 0 or not snapshot.has("power") or snapshot.power.needed >= snapshot.power.supply:
		return ""
	return _tr("power.not_needed").format(snapshot.power) + " "


## Why nothing can be built at a place, or that it can. `spot` is what the simulation says. A
## `warning` takes the place of what the thing does, because a phone has no room for both.
static func about(kind: Dictionary, spot: Dictionary, moves := false, nests := false, warning := "") -> String:
	if spot.refused == null:
		var words := _tr("guns.can_move" if moves else "guns.fits" if kind.has("reach") else "buildings.fits")
		return warning + words.format({"name": title(kind.kind), "seconds": kind.build_seconds}) \
				+ (GunWords.about(kind, moves, nests) if warning.is_empty() else "")
	return PlacingFeature.refusal(spot.refused)


## How a building is, for the panel and for the list of the map.
static func state(building: Dictionary, step: int, steps_per_second: int) -> String:
	var key := "buildings.state.working"
	if building.health == 0:
		key = "buildings.state.broken"
	elif building.ready_at_step > step:
		key = "buildings.state.not_ready"
	return _tr(key).format({"name": title(building.kind), "health": building.health,
			"max_health": building.max_health,
			"seconds": MapTargets.seconds(building.ready_at_step - step, steps_per_second)})


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
