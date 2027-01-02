class_name SupplyWords
## What the game says about orders for supplies and relief crews, and about what guns and mortars
## still need when the outpost pays with goods.


## What an order brings, or why there is none now. `beside_level` is while the next level of the
## outpost is on offer too.
static func about(snapshot: Dictionary, beside_level: bool) -> String:
	var order: Dictionary = snapshot.supply_orders
	match order.refused:
		"too_early":
			return _tr("supply.too_early").format({"fall": order.first_fall})
		"one_order_a_fall":
			return _tr("supply.filled_already")
	return _tr("supply.or" if beside_level else "supply.about").format(
			{"count": order.count, "goods": ChainWords.goods(order.goods), "metal": order.metal})


## When another shield helps most, while there is still time to keep an order for it. Nothing on a map
## whose last falls are no heavier.
static func when_to_shield(snapshot: Dictionary) -> String:
	var from: int = snapshot.get("length", {}).get("heavy_from", 0)
	if snapshot.fall > from or snapshot.get("last_fall", from) < from or snapshot.supply_orders.shield.refused == "no_rare_metal_to_save":
		return ""
	return _tr("supply.shield_when").format({"fall": from})


## What goes short if the outpost gives away so much. Nothing if it cannot, or if enough is left.
static func warning(goods: String, count: int, snapshot: Dictionary) -> String:
	var left := held(goods, snapshot) - count
	if left < 0:
		return ""
	var lines: Array[String] = []
	var need := _guns_need(goods, snapshot)
	if need > left:
		lines.append(_tr("charges.goes.guns").format({"need": need, "goods": ChainWords.goods(goods), "left": left}))
	var mortars: int = snapshot.get("supply_orders", {}).get("mortars_need", 0)
	if mortars > 0 and snapshot.supply_orders.goods == goods:
		lines.append(_tr("supply.mortars").format({"need": mortars, "goods": ChainWords.goods(goods)}))
	return " ".join(lines)


## What a button takes in goods, with how much the outpost has if that is too little.
static func price(goods: String, count: int, snapshot: Dictionary) -> String:
	var has := held(goods, snapshot)
	return _tr("charges.too_few" if has < count else "charges.price").format({"held": has, "count": count, "goods": ChainWords.goods(goods)})


## Why an order cannot be filled now, or nothing if it can.
static func why_not(snapshot: Dictionary) -> String:
	var order: Dictionary = snapshot.supply_orders
	match order.refused:
		null:
			return ""
		"too_early":
			return about(snapshot, false)
		"not_enough_goods":
			return too_little(order.goods, order.count, snapshot)
	return PlacingFeature.refusal(order.refused)


## Why an order cannot pay the rare metal of the next shield now, or nothing if it can.
static func why_no_shield(snapshot: Dictionary) -> String:
	var order: Dictionary = snapshot.supply_orders
	if order.refused != null:
		return why_not(snapshot)
	match order.shield.refused:
		null:
			return ""
		"not_enough_metal":
			return _tr("shields.lacks_metal").format({"metal": order.shield.metal_cost - snapshot.metal})
	return PlacingFeature.refusal(order.shield.refused)


static func too_little(goods: String, count: int, snapshot: Dictionary) -> String:
	return _tr("supply.too_little").format({"count": count, "goods": ChainWords.goods(goods), "held": held(goods, snapshot)})


## How much of some goods the outpost has.
static func held(goods: String, snapshot: Dictionary) -> int:
	for stock: Dictionary in snapshot.get("chains", {}).get("pad", []):
		if stock.goods == goods:
			return stock.count
	return 0


## What the list of the map and a screen reader say about a crew. Nothing for the player's own.
static func of_crew(crew: Dictionary) -> String:
	return _tr("supply.list." + crew.relief) if crew.has("relief") else ""


static func _guns_need(goods: String, snapshot: Dictionary) -> int:
	# Either part may be off, and both say the same.
	for part: String in ["supply_orders", "charges"]:
		if snapshot.get(part, {}).get("goods") == goods:
			return snapshot[part].get("guns_need", 0)
	return 0


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
