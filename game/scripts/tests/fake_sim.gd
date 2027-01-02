extends RefCounted
## Has the same methods as the Rust class. Steps count up and crews move sideways. A test
## sets any other state it wants to see drawn.

var run_seed := 0
var steps := 0
var problem := ""
var on_land := false
## How many columns of tiles have been seen, from the west.
var seen_columns := 32
## Of those, how many from the west have nobody near.
var unwatched_columns := 0
## The last command, and the reason to refuse the next one.
var command := {}
var refusal := ""
## What each saved run holds, by path. A text stands for a file that cannot be opened.
static var saved := {}
## The step on which the phase ends, or 0 for long after the present step.
var phase_ends := 0
var state := {
	"map_size": 16384, "phase": "calm", "fall": 1, "last_fall": 6, "outcome": null,
	"metal": 40, "rare_metal": 5, "repair_metal_per_second": 1, "repair_health_per_second": 2, "shield_metal_cost": 60, "shield_rare_metal_cost": 30,
	"treatment_cost": 5,
	"pad": {"x": 8192, "y": 8192, "radius": 640, "health": 100, "max_health": 100},
	"shields": [_shield(1, 8192, 6000)], "crews": [], "zones": [],
	"piles": [{"id": 4, "x": 6000, "y": 6000, "size": 2, "metal": 20, "rare_metal": 17, "heat": 3, "heat_percent": 81,
			"cools_at_step": 200, "rare_metal_after_cooling": 11}],
}


## Whether maps have lengths of their own.
static var has_lengths := false


func run_length(value: int) -> Dictionary:
	if not has_lengths:
		return {}
	return [{"kind": "short", "falls": 5}, {"kind": "normal", "falls": 8}, {"kind": "hard", "falls": 12}][posmod(value, 3)]


func start(value: int) -> String:
	run_seed = value
	for id: int in [1, 2, 3]:
		state.crews.append(_crew(id, 5500 + id * 1500))
	return problem


func start_on_land(value: int) -> String:
	on_land = true
	return start(value)


## What the run was started with, if lasting upgrades are on.
var progress: Object
var danger := 0


func start_with(value: int, kept: Object, chosen: int) -> String:
	progress = kept
	danger = chosen
	return start(value)


func start_on_land_with(value: int, kept: Object, chosen: int) -> String:
	on_land = true
	return start_with(value, kept, chosen)


## Hills, with a cliff beside the pad and a level place around it.
func region() -> Dictionary:
	var heights := PackedInt32Array()
	var ground := PackedByteArray()
	var fall_risk := PackedByteArray()
	for y in 64:
		for x in 64:
			var near_pad := maxi(absi(x - 32), absi(y - 32)) < 5
			var hill := 0 if near_pad else (x * 37 + y * 91) % 300 + (2000 if x > 40 else 0)
			heights.append(-500 + hill)
			ground.append((x / 8 + y / 8) % 3)
			fall_risk.append(24 if x < 10 else 96)
	return {"size": 64, "heights": heights, "ground": ground, "fall_risk": fall_risk, "generator_version": 1}


## 1 for each tile that has been seen.
func seen() -> PackedByteArray:
	var found := PackedByteArray()
	for index in 64 * 64:
		found.append(1 if index % 64 < seen_columns else 0)
	return found


## 1 for each tile that is in view now.
func in_view() -> PackedByteArray:
	var found := seen()
	for index in found.size():
		if index % 64 < unwatched_columns:
			found[index] = 0
	return found


func save_run(path: String) -> String:
	saved[path] = {"seed": run_seed, "steps": steps, "on_land": on_land, "state": state.duplicate(true)}
	return problem


func load_run(path: String) -> String:
	var found: Variant = saved.get(path, "no_save")
	if found is String:
		return found
	run_seed = found.seed
	steps = found.steps
	on_land = found.on_land
	state = found.state.duplicate(true)
	return ""


func remove_run(path: String) -> String:
	if not problem.is_empty():
		return problem
	saved.erase(path)
	return ""


func steps_per_second() -> int:
	return 20


func platform_check() -> String:
	return "recording"


func send(sent: Dictionary) -> Array:
	command = sent
	if not refusal.is_empty():
		return [{"type": "order_refused", "step": steps, "reason": refusal}]
	if sent.type == "build_shield":
		return [{"type": "shield_placed", "step": steps, "shield": 2, "x": sent.x, "y": sent.y, "ready_at_step": steps + 150}]
	if sent.type == "move_crew":
		var crew: Dictionary = state.crews[sent.crew - 1]
		crew.target_x = sent.x
		crew.target_y = sent.y
		crew.task = "move"
		return [{"type": "crew_ordered", "step": steps, "crew": sent.crew, "task": "move", "x": sent.x, "y": sent.y}]
	if sent.type == "shelter_crew":
		var crew: Dictionary = state.crews[sent.crew - 1]
		crew.merge({"target_x": state.pad.x, "target_y": state.pad.y, "task": "shelter"}, true)
		return [{"type": "crew_ordered", "step": steps, "crew": sent.crew, "task": "shelter", "x": state.pad.x, "y": state.pad.y}]
	if sent.type == "set_shelter_alone":
		return [{"type": "shelter_alone_set", "step": steps, "on": sent.on}]
	return []


func snapshot() -> Dictionary:
	return state.merged({"seed": str(run_seed), "step": steps, "phase_ends_at_step": phase_ends if phase_ends > 0 else steps + 1450})


func step() -> int:
	return steps


func checksum() -> String:
	return "%d-%d" % [run_seed, steps]


func advance(count: int) -> Array:
	steps += count
	for crew: Dictionary in state.crews:
		crew.x = move_toward(crew.x, crew.target_x, 40 * count)
	return [{"type": "advanced", "step": steps}]


func _crew(id: int, x: int) -> Dictionary:
	return {"id": id, "name": ["Flint", "Ember", "Rook"][id - 1], "x": x, "y": 9500, "target_x": x,
			"target_y": 9500, "task": "idle", "can_be_treated": false, "health": 100, "max_health": 100}


func _shield(id: int, x: int, y: int) -> Dictionary:
	return {"id": id, "x": x, "y": y, "radius": 1024, "health": 90, "max_health": 100, "ready_at_step": 0}
