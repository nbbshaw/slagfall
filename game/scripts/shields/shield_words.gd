class_name ShieldWords
## What the game says about a place for a shield.


## `place` is what NewShieldFeature works out for it.
static func about(place: Dictionary) -> String:
	var words := _tr("shields.covers_outpost" if place.covers_pad else "shields.misses_outpost")
	if place.buildings == 0:
		return words
	return words + " " + TranslationServer.translate_plural("shields.covers_buildings", "shields.covers_buildings.many",
			place.buildings).format({"count": place.buildings})


## Why the next shield cannot be paid now, as the simulation would say it, or null. `with_goods` is
## for one whose rare metal is paid by an order for supplies.
static func unpaid(snapshot: Dictionary, with_goods := false) -> Variant:
	if with_goods:
		return snapshot.supply_orders.shield.refused
	if snapshot.metal < snapshot.shield_metal_cost:
		return "not_enough_metal"
	return "not_enough_rare_metal" if snapshot.rare_metal < snapshot.shield_rare_metal_cost else null


## How much is missing for the next shield, or nothing.
static func lack(snapshot: Dictionary, with_goods := false) -> String:
	if with_goods:
		return SupplyWords.why_no_shield(snapshot)
	var metal: int = maxi(snapshot.shield_metal_cost - snapshot.metal, 0)
	var rare: int = maxi(snapshot.shield_rare_metal_cost - snapshot.rare_metal, 0)
	if metal == 0 and rare == 0:
		return ""
	var key := "shields.lacks_both" if metal > 0 and rare > 0 else "shields.lacks_metal" if metal > 0 else "shields.lacks_rare"
	return _tr(key).format({"metal": metal, "rare": rare})


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
