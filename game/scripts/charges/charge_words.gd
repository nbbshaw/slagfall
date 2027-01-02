class_name ChargeWords
extends RefCounted
## How many charges the goods in store give, and where a crew best goes for one. The simulation
## hands them out: this only reads what it shows.


## What the outpost keeps, for the stores at the top, or nothing without goods.
static func stores(snapshot: Dictionary) -> String:
	var lines: Array[String] = []
	for stock: Dictionary in snapshot.get("chains", {}).get("pad", []):
		var words := {"goods": ChainWords.capital(ChainWords.goods(stock.goods)), "count": stock.count, "holds": stock.holds}
		if stock.goods == snapshot.get("charges", {}).get("goods"):
			var charges := _in_stock(stock.count, snapshot)
			var line := TranslationServer.translate_plural("charges.stores", "charges.stores.many", charges).format(
					words.merged({"charges": charges}))
			# A crew that the player sends may take it all the same.
			var need := guns_need(snapshot)
			lines.append(line if need == 0 else _tr("charges.stores.guns").format({"stores": line, "need": need}))
		else:
			lines.append(ChainWords.stock(stock))
	return "\n".join(lines)


## What powder is for, in short sentences, or nothing while neither guns nor crews use it.
static func what_for(snapshot: Dictionary) -> String:
	var gun := gun_with_powder(snapshot)
	var lines: Array[String] = []
	if not gun.is_empty():
		lines.append(_tr("charges.for_guns").format(
				{"goods": ChainWords.capital(ChainWords.goods(gun.powder.goods)), "times": GunWords.times(gun)}))
	if snapshot.has("charges"):
		lines.append(_tr("charges.for_crews").format(
				{"goods": ChainWords.goods(snapshot.charges.goods), "times": snapshot.charges.gather_times}))
	return " ".join(lines)


## The kind of gun that loads with powder, or nothing.
static func gun_with_powder(snapshot: Dictionary) -> Dictionary:
	for kind: Dictionary in snapshot.get("buildings", {}).get("kinds", []):
		if kind.has("powder"):
			return kind
	return {}


## What guns will take from the outpost for the next wave. It can be more than is there.
static func guns_need(snapshot: Dictionary) -> int:
	return snapshot.charges.get("guns_need", 0)


## Whether the guns go short once these crews and those on their way have their charges from this
## place. Guns load only at the outpost.
static func guns_go_short(building: Variant, crews: Array, snapshot: Dictionary) -> bool:
	return building == null and guns_need(snapshot) > 0 and _left_after(crews, snapshot) < guns_need(snapshot)


## What Mortars go short of for longer if powder is taken from this place, with how many they are, or
## nothing. It serves every payment in powder.
static func mortars_miss(building: Variant, snapshot: Dictionary) -> Dictionary:
	for place: Dictionary in snapshot.get("charges", {}).get("mortars_need", []):
		if place.building == building:
			return place
	return {}


## What the outpost has left once every crew that is sent there, and these too, have a charge.
static func _left_after(crews: Array, snapshot: Dictionary) -> int:
	var takers: int = snapshot.crews.filter(func(crew: Dictionary) -> bool: return (
			_goes_to(snapshot.pad, crew) or crew.id in crews and _can_take_one(crew, snapshot))).size()
	return maxi(held(null, snapshot) - takers * int(snapshot.charges.goods_each), 0)


static func _can_take_one(crew: Dictionary, snapshot: Dictionary) -> bool:
	return crew.health > 0 and crew.id not in snapshot.charges.crews and crew.get("food", "") != "resting"


## What the player gives up with the charges that crews now go for at this place: what the guns
## need, if they then go short, what Mortars still lack, and what the deposits still give. Nothing
## without any of these.
static func what_it_costs(building: Variant, snapshot: Dictionary) -> String:
	var goods := ChainWords.goods(snapshot.charges.goods)
	var lines: Array[String] = []
	if guns_go_short(building, [], snapshot):
		lines.append(_tr("charges.goes.guns").format(
				{"need": guns_need(snapshot), "goods": goods, "left": _left_after([], snapshot)}))
	var missed := mortars_miss(building, snapshot)
	if not missed.is_empty():
		lines.append(TranslationServer.translate_plural("charges.goes.mortar", "charges.goes.mortars", missed.mortars).format(
				{"mortars": missed.mortars, "need": missed.count, "goods": goods}))
	var left: Variant = snapshot.charges.get("in_ground")
	if left != null:
		lines.append(_tr("charges.goes.empty" if left == 0 else "charges.goes.ground").format({"left": left, "goods": goods}))
	return " ".join(lines)


## The goods for charges that lie at the outpost for `null`, or at a workshop that makes them.
static func held(building: Variant, snapshot: Dictionary) -> int:
	var stocks: Array = snapshot.chains.pad
	if building != null:
		for work: Dictionary in snapshot.chains.works:
			if work.building == building:
				stocks = work.stocks
	for stock: Dictionary in stocks:
		if stock.goods == snapshot.charges.goods:
			return stock.count
	return 0


## Where a crew best goes for a charge: the closest place that has enough for it and for the
## crews that wait there already. If none has, the outpost if goods for it can still come there, or
## else a workshop. `found` is false if nothing makes them.
static func place(crew: Dictionary, snapshot: Dictionary) -> Dictionary:
	var best := {"building": null, "has_enough": false, "found": false}
	var least := INF
	var makers := _makers(snapshot)
	for building: Variant in [null] + makers:
		var at: Dictionary = snapshot.pad if building == null else _building(building, snapshot)
		var needed: int = snapshot.charges.goods_each * (_waiting_at(at, crew, snapshot) + 1)
		var distance := Vector2(at.x - crew.x, at.y - crew.y).length()
		if held(building, snapshot) >= needed and distance < least:
			least = distance
			best = {"building": building, "has_enough": true, "found": true}
	# One that is not finished yet will make some, and a broken one will not.
	var coming := _makers(snapshot, false)
	if best.found or coming.is_empty():
		return best
	best.found = true
	var reaches_pad: bool = snapshot.chains.belts.any(func(belt: Dictionary) -> bool: return (
			belt.to == null and belt.goods == snapshot.charges.goods))
	if not reaches_pad:
		best.building = coming[0]
	return best


## What the outpost's goods give.
static func in_store(snapshot: Dictionary) -> int:
	return _in_stock(held(null, snapshot), snapshot)


static func _in_stock(count: int, snapshot: Dictionary) -> int:
	return count / int(snapshot.charges.goods_each)


## The workshops that make the goods: those that hand them out now, or all that are not broken.
static func _makers(snapshot: Dictionary, now := true) -> Array:
	return snapshot.chains.works.filter(func(work: Dictionary) -> bool: return (
			work.makes == snapshot.charges.goods and _building(work.building, snapshot).get("health", 0) > 0
			and not (now and work.state == "out_of_use"))
			).map(func(work: Dictionary) -> int: return work.building)


## Other crews that were sent there for a charge and have none yet.
static func _waiting_at(at: Dictionary, crew: Dictionary, snapshot: Dictionary) -> int:
	return snapshot.crews.filter(func(other: Dictionary) -> bool: return (
			other.id != crew.id and _goes_to(at, other))).size()


static func _goes_to(at: Dictionary, crew: Dictionary) -> bool:
	return (crew.health > 0 and crew.task == "fetch_charge"
			and Vector2(crew.target_x - at.x, crew.target_y - at.y).length() <= Orders.SAME_PLACE)


static func _building(id: int, snapshot: Dictionary) -> Dictionary:
	for one: Dictionary in snapshot.get("buildings", {}).get("placed", []):
		if one.id == id:
			return one
	return {}


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
