class_name RunLedger
extends RefCounted
## Counts what happened in a run, for the milestones that Tally remarks on and for the receipt at
## its end. The simulation does not know of it. Like CraterLog, it keeps a small file beside the
## save. Without that file the run goes on, and the counts start from there.

const ENDING := ".ledger"
## Each counts an event by the name that comms.json has for it, so that what an event has to be
## like is written only once.
const COUNTERS: Dictionary[String, String] = {
	"guns_clicked_empty": "gun_not_loaded",
	"orders_refused": "order_refused",
	"nests_hit_by_slag": "nest_hit_by_slag",
	"belts_cut": "belt_cut",
	"trucks_broken": "truck_broken",
	"slag_cooled": "slag_cooled",
	"shields_held": "shield_held",
	"shields_held_large": "shield_held_large",
	"casualties": "person_died",
	"audits_passed": "audit_passed",
	"food_ran_out_count": "food_runs_out",
	"crew_saved_shelter": "crew_saved_shelter",
	"waves_beaten": "wave_beaten",
}
## These follow from several events.
const OTHERS: Array[String] = ["crews_downed", "audits_in_a_row", "zero_casualty_waves"]
## Events that can put a crew down.
const HARM: Array[String] = ["crew_hurt", "fog_hurt_crew", "enemy_hit_crew", "hive_hurt_crew", "explosion_hurt_crew"]

## The kind of land of this run. Empty on flat land.
var biome := ""
## Whether nobody went down or died since the last wave came.
var wave_is_clean := true
## Whether something may have happened that is not counted here.
var partial := false

var _events: Dictionary
var _counts: Dictionary[String, int] = {}
var _down: Dictionary[int, bool] = {}


func _init(events: Dictionary = CommsLines.read_file().get("events", {})) -> void:
	_events = events
	clear()


func clear() -> void:
	for counter: String in COUNTERS.keys() + OTHERS:
		_counts[counter] = 0
	_down.clear()
	wave_is_clean = true
	partial = false


func count(counter: String) -> int:
	return _counts.get(counter, 0)


## Every count, with `biome` and `partial`. A copy, so nobody can change them.
func totals() -> Dictionary:
	var all: Dictionary = {"biome": biome, "partial": partial}
	all.merge(_counts)
	return all


func add(event: Dictionary) -> void:
	match event.type:
		"wave_started":
			wave_is_clean = true
		"person_died":
			wave_is_clean = false
		"crew_recovered", "crew_got_up":
			_down.erase(int(event.crew))
	if event.type in HARM and event.health == 0 and int(event.crew) not in _down:
		_down[int(event.crew)] = true
		_counts.crews_downed += 1
		wave_is_clean = false
	var names := CommsLines.names_of(event, _events)
	for counter in COUNTERS:
		if COUNTERS[counter] in names:
			_counts[counter] += 1
	if event.type == "audit_passed":
		_counts.audits_in_a_row += 1
	elif event.type == "audit_failed":
		_counts.audits_in_a_row = 0
	elif event.type == "wave_beaten" and wave_is_clean:
		_counts.zero_casualty_waves += 1


## Writes them beside the save at `path`, which was made at this step.
func save(path: String, run_seed: String, step: int) -> void:
	var file := FileAccess.open(path + ENDING, FileAccess.WRITE)
	if file != null:
		file.store_string(JSON.stringify({"seed": run_seed, "step": step, "counts": _counts,
				"wave_is_clean": wave_is_clean, "partial": partial}))


## Goes on with the counts of the run in `snapshot`.
func restore(path: String, snapshot: Dictionary) -> void:
	clear()
	for crew: Dictionary in snapshot.crews:
		if crew.health == 0:
			_down[int(crew.id)] = true
	partial = true
	if not FileAccess.file_exists(path + ENDING):
		return
	var json := JSON.new()
	if json.parse(FileAccess.get_file_as_string(path + ENDING)) != OK or not json.data is Dictionary:
		return
	var found: Dictionary = json.data
	if found.get("seed") != str(snapshot.seed) or not found.get("counts") is Dictionary:
		return
	for counter in _counts:
		var value: Variant = found.counts.get(counter)
		if typeof(value) in [TYPE_INT, TYPE_FLOAT]:
			_counts[counter] = maxi(int(value), 0)
	wave_is_clean = found.get("wave_is_clean") == true
	# The game may have closed between writing the run and writing this.
	partial = found.get("partial") != false or found.get("step") != float(snapshot.step)


static func remove(path: String) -> void:
	if FileAccess.file_exists(path + ENDING):
		DirAccess.remove_absolute(path + ENDING)
