class_name HiringWords
## What the game says about hiring crews and feeding them, in whole sentences.


## What one more crew eats and how long the food lasts, beside the price.
static func about(hiring: Dictionary) -> String:
	if hiring.rations_per_crew == 0:
		return ""
	var lines: Array[String] = [
		_tr_n("hiring.about", hiring.rations_per_crew).format({"count": hiring.rations_per_crew}),
		_tr("hiring.eaten" if hiring.eaten_each_calm > 0 else "hiring.stock").format(
				{"rations": hiring.rations, "eaten": hiring.eaten_each_calm}),
	]
	if hiring.calms_left_with_one_more != null:
		lines.append(_tr_n("hiring.lasts", hiring.calms_left_with_one_more).format({"count": hiring.calms_left_with_one_more}))
	return " ".join(lines)


## A sentence about one crew or several, by their names.
static func of_crews(key: String, names: Array) -> String:
	return _tr_n(key, names.size()).format({"crews": Orders.names_of(names)})


## What the list of the map says about a crew. Nothing for one that has food.
static func of_crew(crew: Dictionary) -> String:
	if crew.get("food", "fed") != "fed":
		return _tr("hiring.list." + crew.food)
	return _tr("hiring.list.runs_out") if crew.get("food_runs_out", false) else ""


static func _tr(key: String) -> String:
	return TranslationServer.translate(key)


static func _tr_n(key: String, count: int) -> String:
	return TranslationServer.translate_plural(key, key + ".many", count)
