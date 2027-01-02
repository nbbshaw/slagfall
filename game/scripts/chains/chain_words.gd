class_name ChainWords
## What the game says about goods, belts, deposits and workshops. `chains` is that part of the
## snapshot.


## The name of goods, as inside a sentence. Those without one yet show what the simulation calls them.
static func goods(good: String) -> String:
	var key := "chains.goods." + good
	var words := _tr(key)
	return good.replace("_", " ") if words == key else words


## How a drill or workshop gets on, or nothing for any other building.
static func work(building: int, chains: Dictionary) -> String:
	for one: Dictionary in chains.works:
		if one.building == building and one.state != "out_of_use":
			var key: String = "chains.work." + one.state
			if one.state in ["slow", "stopped"]:
				key += ".full" if one.lacks == null else ".lacks"
			return _tr(key).format({"goods": goods(one.makes if one.lacks == null else one.lacks)})
	return ""


## The same in a word or two for the map, and only where the player should do something.
static func trouble(one: Dictionary) -> String:
	if one.state == "empty":
		return _tr("chains.map.empty")
	if one.state != "stopped":
		return ""
	if one.lacks == null:
		return _tr("chains.map.full")
	return _tr("chains.map.lacks").format({"goods": goods(one.lacks)})


## What a belt to the outpost brings, for the map, such as "18 powder a fall", or nothing for any other.
static func brings(one: Dictionary) -> String:
	if one.to != null or one.goods_a_fall == 0:
		return ""
	return _tr("chains.map.brings").format({"count": one.goods_a_fall, "goods": goods(one.goods)})


## What a belt carries, from where to where, and what is wrong with it. `names` gives the name
## of a building by its id.
static func belt(one: Dictionary, names: Callable, step: int, steps_per_second: int) -> String:
	return _tr("chains.belt").format({"goods": goods(one.goods), "from": names.call(one.from),
			"to": end(one.to, names)}) + " " + belt_state(one, step, steps_per_second) + ("\n" + _tr("chains.map.slowest") if one.get("slowest", false) else "")


## The part of it that the map does not show, for the panel.
static func belt_state(one: Dictionary, step: int, steps_per_second: int) -> String:
	var state := _tr("chains.belt.carries").format({"count": roundi(one.goods_an_hour / 60.0)}) if one.to != null \
			else _tr("chains.belt.brings").format({"count": one.goods_a_fall})
	if not one.cuts.is_empty():
		state = TranslationServer.translate_plural("chains.belt.cut", "chains.belt.cut.many", one.cuts.size()).format(
				{"count": one.cuts.size()})
	elif one.waits:
		state = _tr("chains.belt.waits")
	elif one.ready_at_step > step:
		state = _tr("chains.belt.not_ready").format(
				{"seconds": MapTargets.seconds(one.ready_at_step - step, steps_per_second)})
	if one.get("first", false):
		state += " " + _tr("chains.belt.first")
	return state


## The end of a belt, which is the pad if there is no building.
static func end(building: Variant, names: Callable) -> String:
	return _tr("chains.the_pad") if building == null else names.call(building)


static func deposit(one: Dictionary) -> String:
	if one.left == 0:
		return _tr("chains.deposit.empty").format({"goods": goods(one.goods)})
	var key := "chains.deposit.free" if one.building == null else "chains.deposit.drilled"
	return _tr(key).format({"goods": goods(one.goods), "left": one.left, "held": one.held})


## What lies somewhere and how much fits there, such as "Powder 4/10".
static func stock(one: Dictionary) -> String:
	return _tr("chains.stores").format({"goods": capital(goods(one.goods)), "count": one.count, "holds": one.holds})


## Everything a drill or workshop holds, or nothing for any other building.
static func stocks(building: int, chains: Dictionary) -> String:
	for one: Dictionary in chains.works:
		if one.building == building:
			return ", ".join(one.stocks.map(stock))
	return ""


## For the map: what a finished drill or workshop has made and still holds.
static func made(one: Dictionary) -> String:
	if one.state == "out_of_use":
		return ""
	for held: Dictionary in one.stocks:
		if held.goods == one.makes:
			return stock(held)
	return ""


static func capital(words: String) -> String:
	return words.left(1).to_upper() + words.substr(1)


static func pad(chains: Dictionary) -> String:
	var lines: Array = chains.pad.map(func(stock: Dictionary) -> String:
		return _tr("chains.pad").format({"goods": goods(stock.goods), "count": stock.count, "holds": stock.holds}))
	return "\n".join(lines)


## What taking up the belts of a building gives back. They go when it does.
static func refund(building: int, snapshot: Dictionary) -> int:
	var chains: Dictionary = snapshot.get("chains", {})
	# While belts can split, two of them can share a stretch, so only the simulation knows.
	if chains.has("belt_refunds"):
		for one: Dictionary in chains.belt_refunds:
			if one.building == building:
				return one.metal
		return 0
	var metal := 0
	for one: Dictionary in chains.get("belts", []):
		if building in [one.from, one.to]:
			metal += one.refund
	return metal


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
