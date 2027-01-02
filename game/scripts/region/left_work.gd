class_name LeftWork
extends RefCounted
## Says what crews leave unfinished when an order takes them away from it, because a crew stays
## chosen after an order, and the next tap can send it off by mistake.

## Gathering and walking are left out. Nothing is lost by stopping those.
const WORK: Array[String] = ["repair_pad", "repair_shield", "repair_building", "repair_belt", "repair_road",
		"repair_truck", "repair_mender", "raise_wall", "build_memorial", "set_up_building", "move_building"]
## What an order can send a crew to do besides that work.
const OTHERS: Array[String] = ["move", "shelter", "gather", "take_truck", "fetch", "break_site", "turn_site",
		"break_nest", "break_pods", "fetch_charge"]


## In words, or nothing if no crew left its work. `before` and `after` are the crews of a snapshot
## on both sides of an order.
static func words(before: Array, after: Array) -> String:
	var left: Array[Dictionary] = []
	for crew: Dictionary in after:
		for was: Dictionary in before:
			if was.id == crew.id and was.task in WORK and crew.health > 0 and _is_elsewhere(was, crew):
				left.append({"name": crew.name, "was": was.task, "now": crew.task})
	if left.is_empty():
		return ""
	var what: Dictionary = left[0]
	if left.size() > 1:
		return _say("screen.left_work.several").format({
				"crews": Orders.names_of(left.map(func(crew: Dictionary) -> String: return crew.name))})
	var work := _say("screen.left_work.stops." + what.was)
	if what.now == what.was:
		return _say("screen.left_work.another").format({"crew": what.name, "work": work})
	if what.now not in WORK and what.now not in OTHERS:
		return _say("screen.left_work.only").format({"crew": what.name, "work": work})
	return _say("screen.left_work").format({"crew": what.name, "work": work, "next": _say("screen.left_work.to." + what.now)})


## The same order again changes nothing.
static func _is_elsewhere(was: Dictionary, crew: Dictionary) -> bool:
	return crew.task != was.task or Vector2(crew.target_x - was.target_x, crew.target_y - was.target_y).length() > Orders.SAME_PLACE


static func _say(key: String) -> String:
	return str(TranslationServer.translate(key))
