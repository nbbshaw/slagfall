class_name CraterLog
extends RefCounted
## Remembers where slag landed, for the craters after Continue. They change no rule, so the
## simulation's save does not hold them. This is a small file beside it. Without the file, or
## with one that cannot be read, the run goes on without its old craters.

const ENDING := ".craters"
## Enough for the longest runs, with more than the ground can show.
const MOST := 256

## Each has `x` and `y` in the simulation's units, `size` and `step`.
var craters: Array[Dictionary] = []

var _changed := true


func add(event: Dictionary) -> void:
	craters.append({"x": int(event.x), "y": int(event.y), "size": int(event.size), "step": int(event.step)})
	if craters.size() > MOST:
		craters.pop_front()
	_changed = true


func clear() -> void:
	craters.clear()
	_changed = true


## Writes them beside the save at `path`, if there are others than the last time.
func save(path: String, run_seed: String) -> void:
	if not _changed:
		return
	var file := FileAccess.open(path + ENDING, FileAccess.WRITE)
	if file != null:
		file.store_string(JSON.stringify({"seed": run_seed, "craters": craters}))
		_changed = false


## Reads those of the run with this seed, up to the step where it was saved.
func restore(path: String, run_seed: String, step: int) -> void:
	clear()
	if not FileAccess.file_exists(path + ENDING):
		return
	var json := JSON.new()
	if json.parse(FileAccess.get_file_as_string(path + ENDING)) != OK or not json.data is Dictionary:
		return
	var found: Variant = json.data.get("craters")
	if json.data.get("seed") != run_seed or not found is Array:
		return
	for crater: Variant in found:
		if _is_crater(crater) and crater.step <= step:
			add(crater)


static func remove(path: String) -> void:
	if FileAccess.file_exists(path + ENDING):
		DirAccess.remove_absolute(path + ENDING)


static func _is_crater(crater: Variant) -> bool:
	return (crater is Dictionary and ["x", "y", "size", "step"].all(func(part: String) -> bool: return typeof(crater.get(part)) in [TYPE_INT, TYPE_FLOAT])
			and crater.size >= 1 and crater.size <= FallForecast.HUGE)
