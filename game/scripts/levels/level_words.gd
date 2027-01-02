class_name LevelWords
## What the game says about the levels of the outpost and about specialists.

const FIGHTER_RULES := "res://data/fighters.json"


## What the next level brings.
static func about(snapshot: Dictionary) -> String:
	var levels: Dictionary = snapshot.levels
	var rigs := _rigs_at(levels.level + 1) if snapshot.has("fighters") else 0
	return _tr("levels.about" if rigs == 0 else "levels.about.rigs").format(
			{"next": levels.level + 1, "count": rigs})


## What one kind of specialist is good at.
static func of_job(one: Dictionary) -> String:
	return _tr("levels.about." + one.specialist).format({"gather": _speed(one.gather_percent), "build": _speed(one.build_percent)})


static func price(next: Dictionary) -> String:
	return _tr("levels.buy" if next.rare_metal_cost > 0 else "levels.buy.metal_only").format(
			{"metal": next.metal_cost, "rare": next.rare_metal_cost})


## The price that is partly in goods, and how much of those the outpost has if that is too little.
static func price_with_goods(next: Dictionary, snapshot: Dictionary) -> String:
	var price: Dictionary = next.with_goods
	return _tr("levels.buy.goods.rare" if next.rare_metal_cost > 0 else "levels.buy.goods").format(
			{"metal": price.metal_cost, "rare": next.rare_metal_cost, "goods": SupplyWords.price(price.goods, price.goods_cost, snapshot)})


## What the list of the map says about a crew. Nothing for one that does everything.
static func of_crew(crew: Dictionary) -> String:
	return _tr("levels.list." + crew.specialist) if crew.has("specialist") else ""


static func _speed(percent: int) -> String:
	match percent:
		200:
			return _tr("levels.speed.twice")
		50:
			return _tr("levels.speed.half")
	return _tr("levels.speed").format({"percent": percent})


static func _rigs_at(level: int) -> int:
	var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(FIGHTER_RULES))
	return rules.most_by_level[mini(level, rules.most_by_level.size()) - 1]


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)
