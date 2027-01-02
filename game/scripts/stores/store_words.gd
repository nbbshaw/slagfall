class_name StoreWords
extends RefCounted
## Everything that is stored, in lines: at the outpost, in drills and workshops, and in guns.


static func lines(snapshot: Dictionary) -> PackedStringArray:
	var found := PackedStringArray()
	var chains: Dictionary = snapshot.get("chains", {})
	if not chains.get("pad", []).is_empty():
		found.append(_tr("stores.outpost").format({"stocks": ChargeWords.stores(snapshot).replace("\n", _tr("stores.between"))}))
		var loads := _guns_it_loads(snapshot)
		if loads >= 0:
			found.append(str(TranslationServer.translate_plural("stores.loads", "stores.loads.many", loads)).format({"count": loads}))
	var left: Variant = snapshot.get("charges", {}).get("in_ground")
	if left != null:
		found.append(_tr("stores.ground").format({"left": left, "goods": ChainWords.goods(snapshot.charges.goods)}))
	var placed: Array = snapshot.get("buildings", {}).get("placed", [])
	for building: Dictionary in placed:
		var holds := _held_in(building, snapshot)
		if not holds.is_empty():
			found.append(_tr("stores.building").format({"name": _name_of(building, placed), "stocks": holds}))
	return found


static func _held_in(building: Dictionary, snapshot: Dictionary) -> String:
	if building.has("powder"):
		return _in_gun(building, snapshot)
	for work: Dictionary in snapshot.get("chains", {}).get("works", []):
		if work.building == building.id:
			return _tr("stores.between").join(work.stocks.map(func(stock: Dictionary) -> String:
				return _tr("stores.holds").format({"goods": _capital(ChainWords.goods(stock.goods)), "count": stock.count, "holds": stock.holds})))
	return ""


static func _in_gun(gun: Dictionary, snapshot: Dictionary) -> String:
	var powder: Dictionary = _kind_of(gun, snapshot).get("powder", {})
	if powder.is_empty():
		return ""
	if gun.health == 0 or gun.setup_steps_left > 0:
		return _tr("stores.gun.not_ready")
	var times := GunWords.times(_kind_of(gun, snapshot))
	if gun.powder.loaded:
		return _tr("stores.gun.loaded").format({"times": times})
	var goods := ChainWords.goods(powder.goods)
	if not gun.powder.on:
		return _tr("stores.gun.off").format({"goods": _capital(goods)})
	return _tr("stores.gun.loads").format({"count": powder.goods_each, "goods": goods, "times": times})


## How many guns can load from what the outpost has, or -1 without guns that would.
static func _guns_it_loads(snapshot: Dictionary) -> int:
	var wanting := 0
	var each := 0
	var goods := ""
	for building: Dictionary in snapshot.get("buildings", {}).get("placed", []):
		if building.has("powder") and building.powder.on and not building.powder.loaded and building.health > 0 and building.setup_steps_left == 0:
			var powder: Dictionary = _kind_of(building, snapshot).get("powder", {})
			wanting += 1
			each = powder.get("goods_each", 0)
			goods = powder.get("goods", "")
	if each == 0:
		return -1
	for stock: Dictionary in snapshot.chains.pad:
		if stock.goods == goods:
			return mini(stock.count / each, wanting)
	return 0


static func _kind_of(building: Dictionary, snapshot: Dictionary) -> Dictionary:
	for kind: Dictionary in snapshot.buildings.kinds:
		if kind.kind == building.kind:
			return kind
	return {}


## With a number if there are more of its kind.
static func _name_of(building: Dictionary, placed: Array) -> String:
	var alike := placed.filter(func(other: Dictionary) -> bool: return other.kind == building.kind)
	var title := BuildingWords.title(building.kind)
	return title if alike.size() == 1 else _tr("stores.numbered").format({"name": title, "number": alike.find(building) + 1})


static func _capital(words: String) -> String:
	return words.left(1).to_upper() + words.substr(1)


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
