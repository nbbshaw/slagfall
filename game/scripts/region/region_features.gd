class_name RegionFeatures
extends Node3D
## Every feature of a region, and what the region screen asks all of them at once.

## One line for each. Those further up win when two things are equally close to a tap.
const ALL: Array[Script] = [
	preload("res://scripts/rough/rough_feature.gd"),
	preload("res://scripts/people/people_feature.gd"),
	preload("res://scripts/buildings/buildings_feature.gd"),
	preload("res://scripts/weather/weather_feature.gd"),
	preload("res://scripts/scouting/scouting_feature.gd"),
	preload("res://scripts/stages/stages_feature.gd"),
	preload("res://scripts/beacon/beacon_feature.gd"),
	preload("res://scripts/waves/waves_feature.gd"),
	preload("res://scripts/lobbers/lobbers_feature.gd"),
	preload("res://scripts/hive/hive_feature.gd"),
	preload("res://scripts/chains/chains_feature.gd"),
	preload("res://scripts/roads/roads_feature.gd"),
	preload("res://scripts/walls/walls_feature.gd"),
	preload("res://scripts/power/power_feature.gd"),
	preload("res://scripts/shields/new_shield_feature.gd"),
	preload("res://scripts/upgrades/upgrades_feature.gd"),
	preload("res://scripts/trucks/trucks_feature.gd"),
	preload("res://scripts/trucks/loads_feature.gd"),
	preload("res://scripts/vents/vents_feature.gd"),
	preload("res://scripts/hiring/hiring_feature.gd"),
	preload("res://scripts/fetching/fetching_feature.gd"),
	preload("res://scripts/charges/charges_feature.gd"),
	preload("res://scripts/loss/loss_feature.gd"),
	preload("res://scripts/stores/stores_feature.gd"),
	preload("res://scripts/finish/finish_feature.gd"),
	preload("res://scripts/levels/levels_feature.gd"),
	preload("res://scripts/rigs/rigs_feature.gd"),
	preload("res://scripts/lasting/lasting_feature.gd"),
]

var _snapshot := {}


## The features that this run has.
func used() -> Array[RegionFeature]:
	var found: Array[RegionFeature] = []
	for feature: RegionFeature in get_children():
		if not _snapshot.is_empty() and feature.is_on(_snapshot):
			found.append(feature)
	return found


func clear() -> void:
	_snapshot = {}
	for feature: RegionFeature in get_children():
		feature.clear()


func show_snapshot(snapshot: Dictionary, steps_per_second: int) -> void:
	_snapshot = snapshot
	for feature in used():
		feature.show_snapshot(snapshot, steps_per_second)


func draw(part_step: float) -> void:
	for feature in used():
		feature.draw(part_step)


func show_event(event: Dictionary) -> void:
	for feature in used():
		feature.show_event(event)


func show_choice(orders: Orders) -> void:
	for feature in used():
		feature.show_choice(orders.chosen_crew(), orders.chosen_thing(feature), orders.placing == feature)


## Everything that can be chosen, with the `feature` it belongs to.
func things() -> Array[Dictionary]:
	var found: Array[Dictionary] = []
	for feature in used():
		for thing in feature.things(_snapshot):
			thing["feature"] = feature
			found.append(thing)
	return found


func unit_at_badge(at: Vector2, reach: float) -> Dictionary:
	for feature in used():
		var unit := feature.unit_at_badge(at, reach)
		if not unit.is_empty():
			return unit
	return {}


func words_at(kind: String, at: Vector2i) -> String:
	return _join(used().map(func(feature: RegionFeature) -> String: return feature.words_at(kind, at)))


## What features say about a crew in the list of the map.
func words_for_crew(id: int) -> String:
	return _join(used().map(func(feature: RegionFeature) -> String: return feature.words_for_crew(id)))


func labels() -> Array:
	var found := []
	for feature in used():
		found.append_array(feature.labels())
	return found


## A button for everything that can be put on the map. Those of features that are off are hidden.
func offers() -> Array[Button]:
	var found: Array[Button] = []
	for feature: RegionFeature in get_children():
		found.append_array(feature.offers())
	return found


## The feature that a tap on the outpost opens now, or null.
func at_outpost() -> RegionFeature:
	for feature in used():
		if feature.opens_at_outpost():
			return feature
	return null


## What stands on the ground and throws a shadow, by name.
func standing() -> Dictionary[String, Node3D]:
	var found: Dictionary[String, Node3D] = {}
	for feature in used():
		found.merge(feature.standing())
	return found


## The same for many things that share a mesh: where each stands, by that mesh and its name.
func crowds() -> Dictionary[Mesh, Dictionary]:
	var found: Dictionary[Mesh, Dictionary] = {}
	for feature in used():
		found.merge(feature.crowds())
	return found


## The landing zones whose size a feature says itself.
func named_zones() -> Array:
	var found := []
	for feature in used():
		found.append_array(feature.zones_it_names())
	return found


## Where enemies come from now.
func ways_in() -> Array[Vector3]:
	var found: Array[Vector3] = []
	for feature in used():
		found.append_array(feature.ways_in())
	return found


func width_at(place: Vector2i, snapshot: Dictionary) -> float:
	var width := 0.0
	# The land is drawn before the features know this snapshot.
	for feature: RegionFeature in get_children():
		if feature.is_on(snapshot):
			width = maxf(width, feature.width_at(place, snapshot))
	return width


## The notes for each crew that has any. If two features have one, the first counts.
func crew_notes() -> Dictionary[int, String]:
	var found: Dictionary[int, String] = {}
	for feature in used():
		found.merge(feature.crew_notes())
	return found


func crews_to_move() -> Array[int]:
	var found: Array[int] = []
	for feature in used():
		found.append_array(feature.crews_to_move())
	return found


## The shorter form of those notes, where there is one.
func short_notes() -> Dictionary[int, String]:
	var found: Dictionary[int, String] = {}
	var has_note := {}
	for feature in used():
		var short := feature.short_notes()
		for id in feature.crew_notes():
			if id not in has_note:
				has_note[id] = true
				if id in short:
					found[id] = short[id]
	return found


## The words of a report, after the reason for the end of a run and before what each feature adds.
func add_to_report(text: String, whole_run: bool) -> String:
	var reasons: Array = used().map(func(feature: RegionFeature) -> String: return feature.reason()) if whole_run else []
	return _join(reasons + [text] + used().map(func(feature: RegionFeature) -> String: return feature.report(whole_run)))


## The key of the title for the report at the end of a run. The first feature that has one decides.
func end_title(outcome: String) -> String:
	for feature in used():
		var title := feature.end_title(outcome)
		if not title.is_empty():
			return title
	return "screen.report." + outcome


## The losses that the features add to those the report knows itself.
func losses() -> int:
	return used().reduce(func(sum: int, feature: RegionFeature) -> int: return sum + feature.losses(), 0)


func _join(parts: Array) -> String:
	return "\n".join(parts.filter(func(part: String) -> bool: return not part.is_empty()))
