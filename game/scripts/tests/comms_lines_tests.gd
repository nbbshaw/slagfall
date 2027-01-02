extends SceneTree
## Checks that every radio line is complete, and that some moment of the game can lead to it.
## Run: godot --headless --path game --script res://scripts/tests/comms_lines_tests.gd

const WORDS := "res://text/comms.csv"
const RULES := "res://text/comms.json"
## The guide to the simulation's events. A Rust test keeps its examples true.
const EVENTS_GUIDE := "res://../crates/sim/FORMATS.md"
const WEATHER := "res://data/weather.json"

const ARCHETYPES: Array[String] = ["any", "veteran", "sarcastic", "rookie", "unbothered"]
const BIOMES: Array[String] = ["canyon", "fungus_forest", "glass_desert", "megastructure", "polar_ice", "slag_sea"]
## Moments, facts, states and counts that the comms director works out by itself.
const OWN_MOMENTS: Array[String] = ["site_arrival", "ambient_calm", "half_way", "all_sheltered", "food_out"]
const FACTS: Array[String] = ["no_casualties", "narrow_escape", "close_call", "crew_nearby", "shield_full"]
const STATES: Array[String] = [
	"in_slagfall", "in_wave", "in_fog", "in_gale", "in_flare", "in_cold_snap", "power_short", "food_out",
	"question_open",
]
const COUNTERS: Array[String] = [
	"guns_clicked_empty", "orders_refused", "nests_hit_by_slag", "belts_cut", "trucks_broken", "slag_cooled",
	"shields_held", "shields_held_large", "casualties", "crews_downed", "audits_passed", "audits_in_a_row",
	"food_ran_out_count", "crew_saved_shelter", "zero_casualty_waves", "waves_beaten",
]
## Moments whose events the director counts for the receipt, so they must stay.
const COUNTED: Array[String] = [
	"gun_not_loaded", "order_refused", "nest_hit_by_slag", "belt_cut", "truck_broken", "slag_cooled",
	"shield_held", "shield_held_large", "person_died", "audit_passed", "audit_failed", "food_runs_out",
	"crew_saved_shelter", "wave_beaten",
]
const ROLES: Array[String] = ["id", "speaker", "events", "priority", "archetype", "biome", "world_bubble"]
const EXTRAS: Array[String] = ["priorities", "needs", "chance", "sincere", "waits_for"]

var _failed := 0
var _words: Dictionary[String, String] = {}
var _rules: Dictionary
## How often each key is used.
var _used: Dictionary[String, int] = {}


func _initialize() -> void:
	await process_frame
	_rules = JSON.parse_string(FileAccess.get_file_as_string(RULES))
	_read_words()
	_test_moments()
	_test_lines()
	_test_groups()
	_test_banter()
	_test_every_biome()
	_test_weather_fits_the_land()
	for key in _words:
		_check(_used.get(key, 0) == 1, "%s is used once, not %d times" % [key, _used.get(key, 0)])
	_check(_words.size() == 293, "all 293 lines are there, not %d" % _words.size())
	print("Failed checks of the radio lines: %d" % _failed)
	quit(1 if _failed else 0)


func _read_words() -> void:
	var file := FileAccess.open(WORDS, FileAccess.READ)
	_check(file.get_csv_line() == PackedStringArray(["keys", "en", "_notes"]), "the words have their columns")
	while not file.eof_reached():
		var row := file.get_csv_line()
		if row.size() < 2:
			continue
		_check(row.size() == 3 and not row[1].strip_edges().is_empty() and not row[2].is_empty(), "%s is complete" % row[0])
		_check(row[0] not in _words, "%s is there once" % row[0])
		_check(row[1] not in _words.values(), "no other line says the same as %s" % row[0])
		_check("{" not in row[1] and "*" not in row[1], "%s has no blanks or marks" % row[0])
		_words[row[0]] = row[1]
		_check(tr(row[0]) == row[1], "%s reaches the game unharmed" % row[0])


## Every moment must be one that the simulation can really bring about.
func _test_moments() -> void:
	var guide := FileAccess.get_file_as_string(EVENTS_GUIDE)
	var examples := {}
	for line in guide.split("\n"):
		if line.begins_with('{"step":') and '"type":' in line:
			var event: Variant = JSON.parse_string(line)
			if event is Dictionary:
				examples.get_or_add(event.type, []).append(event)
	for moment: String in _rules.events:
		var ways: Array = _rules.events[moment]
		_check(ways.is_empty() == (moment in OWN_MOMENTS), "%s comes from the simulation or the director" % moment)
		for way: Dictionary in ways:
			_check("| `%s`" % way.type in guide or ", `%s`" % way.type in guide, "the simulation has the event %s" % way.type)
			_check(way.keys().all(func(part: String) -> bool: return part in ["type", "if", "at_least", "below"]), "%s asks in a known way" % moment)
			for part: String in ["if", "at_least", "below"]:
				for field: String in way.get(part, {}):
					_check(examples.has(way.type), "the guide shows a %s, so that its fields can be checked" % way.type)
					_check(examples.get(way.type, []).any(func(event: Dictionary) -> bool: return event.has(field)),
							"%s has the field %s" % [way.type, field])
			for field: String in way.get("if", {}):
				var wanted: Variant = way["if"][field]
				for value: Variant in wanted if wanted is Array else [wanted]:
					if value is String:
						_check("`%s`" % value in guide or '"%s"' % value in guide, "%s can have the %s %s" % [way.type, field, value])
	for moment in COUNTED:
		_check(_rules.events.has(moment), "%s can be counted" % moment)


func _test_lines() -> void:
	for line: Dictionary in _rules.lines:
		for part in ROLES:
			_check(line.has(part), "%s has its %s" % [line.id, part])
		_check(line.keys().all(func(part: String) -> bool: return part in ROLES + EXTRAS), "%s has only known parts" % line.id)
		_use(line.id)
		_check(line.speaker in ["tally", "crew"] and line.id.begins_with("comms.%s." % line.speaker), "%s has a speaker" % line.id)
		_check(line.archetype == null if line.speaker == "tally" else line.archetype in ARCHETYPES, "%s has an archetype if a crew says it" % line.id)
		_check(line.world_bubble == (line.speaker == "crew"), "%s is shown in the right place" % line.id)
		_check_priority(line.priority, line.id)
		_check_moments(line.events, line.id)
		_check_biome(line.biome, line.id)
		for moment: String in line.get("priorities", {}):
			_check(moment in line.events, "%s answers %s, which has its own priority" % [line.id, moment])
			_check_priority(line.priorities[moment], line.id)
		for fact: String in line.get("needs", []):
			_check(fact in FACTS, "%s needs a fact that the director knows" % line.id)
		_check_chance(line)
		_check(not line.has("waits_for") or not line.waits_for.is_empty(), "%s says what it waits for" % line.id)


func _test_groups() -> void:
	for ladder: Dictionary in _rules.ladders:
		_check_moments([ladder.event], ladder.id)
		_check(ladder.window_seconds == 90 and ladder.tiers.size() == 3, "%s has three steps in 90 seconds" % ladder.id)
		ladder.tiers.map(_use)
	for pair: Dictionary in _rules.compounds:
		_check(pair.states.size() == 2 and pair.states[0] != pair.states[1], "%s is two troubles" % pair.id)
		_check(pair.states.all(func(state: String) -> bool: return state in STATES), "%s has known states" % pair.id)
		_use(pair.line)
	for milestone: Dictionary in _rules.milestones:
		_check(milestone.counter in COUNTERS and milestone.at > 0, "%s has a count" % milestone.line)
		_use(milestone.line)
	_check(_rules.waivers.size() == 8, "eight steps of the tech tree have small print")
	_rules.waivers.values().map(_use)


func _test_banter() -> void:
	var ids := {}
	for pair: Dictionary in _rules.banter:
		_check(pair.id not in ids, "the banter %s is there once" % pair.id)
		ids[pair.id] = true
		_check_moments(pair.events, pair.id)
		_check_biome(pair.biome, pair.id)
		_check_chance(pair)
		if pair.get("escalated", false):
			_check(_rules.ladders.any(func(ladder: Dictionary) -> bool: return ladder.event in pair.events), "%s has a ladder to climb" % pair.id)
		_use(pair.tally)
		_use(pair.crew)


func _test_every_biome() -> void:
	for biome in BIOMES:
		var here: Array = _rules.lines.filter(func(line: Dictionary) -> bool: return line.biome == biome and not line.has("waits_for"))
		for speaker: String in ["tally", "crew"]:
			_check(here.any(func(line: Dictionary) -> bool: return line.speaker == speaker and "site_arrival" in line.events),
					"%s says something on arriving in %s" % [speaker, biome])
		for archetype in ARCHETYPES:
			_check(here.any(func(line: Dictionary) -> bool: return line.archetype == archetype), "%s has a line for %s" % [biome, archetype])
		_check(_rules.banter.any(func(pair: Dictionary) -> bool: return pair.biome == biome), "%s has banter" % biome)


## A line for one type of land and one kind of weather is never heard if that weather never
## comes there. Such a line must say that it waits, or have another moment too.
func _test_weather_fits_the_land() -> void:
	var regions: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(WEATHER)).regions
	for line: Dictionary in _rules.lines:
		if line.biome == null or line.has("waits_for"):
			continue
		_check(line.events.any(func(moment: String) -> bool:
			return _rules.events.get(moment, []).all(func(way: Dictionary) -> bool:
				return way.type != "weather_started" or way["if"].weather in regions[line.biome])),
				"%s can come in %s" % [line.id, line.biome])


func _use(key: String) -> void:
	_check(key in _words, "%s has words" % key)
	_used[key] = _used.get(key, 0) + 1


func _check_moments(moments: Array, id: String) -> void:
	_check(not moments.is_empty(), "%s has a moment" % id)
	for moment: String in moments:
		_check(_rules.events.has(moment), "%s answers the known moment %s" % [id, moment])


func _check_biome(biome: Variant, id: String) -> void:
	_check(biome == null or biome in BIOMES, "%s is for a known type of land" % id)


func _check_priority(priority: float, id: String) -> void:
	_check(priority in [0.0, 1.0, 2.0, 3.0, 4.0], "%s has a priority from 0 to 4" % id)


func _check_chance(entry: Dictionary) -> void:
	_check(entry.get("chance", 100) > 0 and entry.get("chance", 100) <= 100, "%s has a chance" % entry.id)


func _check(passed: bool, what: String) -> void:
	if not passed:
		_failed += 1
		printerr("FAILED: " + what)
