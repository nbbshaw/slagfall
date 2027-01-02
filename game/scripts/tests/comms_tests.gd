extends SceneTree
## Checks what Tally and the crews choose to say, and when. The lines here are made up, so that a
## new line in the game cannot break this. Ends with a real run.
## Run: godot --headless --path game --script res://scripts/tests/comms_tests.gd

const BIOMES: Array[String] = ["canyon", "fungus_forest", "glass_desert", "megastructure", "polar_ice", "slag_sea"]
const SETTINGS_FILE := "user://test_comms_settings.cfg"
const SAVE := "user://test_comms.save"
## Nothing is left to chance, so that a test can say what comes when.
const PACE := {
	"enabled": true, "arrival_seconds": [3, 5], "crew_arrival_seconds": [4, 7], "banner_seconds": [10, 10],
	"event_seconds": [30, 30], "bubble_seconds": [5, 5], "banter_seconds": [75, 75], "reply_seconds": [1.5, 2],
	"ambient_seconds": [50, 50], "compound_seconds": [90, 90], "biome_percent": 40, "banter_percent": 100, "remembered": 25,
}

var _failed := 0
var _sim: FakeLink
var _comms: CommsDirector
## Every line said since the last look, and how often everything was taken away.
var _heard: Array[Dictionary] = []
var _silences := 0
## Set to false, the screen has no room.
var _has_room := true


## Lets a test send any event.
class FakeLink:
	extends SimLink
	var land := "canyon"
	var state := {}
	func _init() -> void:
		ledger = RunLedger.new(EVENTS)
		paused = false
	func steps_per_second() -> int: return 10
	func step() -> int: return 100
	func region() -> Dictionary: return {"biome": land}
	func snapshot() -> Dictionary:
		return state
	func hear(type: String, fields := {}) -> void:
		var event := {"type": type, "step": 100}.merged(fields, true)
		ledger.add(event)
		event_received.emit(event)
	func _process(_delta: float) -> void: pass
	func _exit_tree() -> void: pass


class ErrorCounter:
	extends Logger
	var count := 0
	func _log_error(_function: String, _file: String, _line: int, _code: String, _rationale: String,
			_editor_notify: bool, _error_type: int, _backtraces: Array[ScriptBacktrace]) -> void:
		count += 1


const EVENTS := {
	"site_arrival": [], "ambient_calm": [], "half_way": [], "all_sheltered": [],
	"belt_cut": [{"type": "belt_cut"}],
	"power_short": [{"type": "power_short"}],
	"order_refused": [{"type": "order_refused", "if": {"reason": ["no_way_there", "crew_resting"]}}],
	"shield_repaired": [{"type": "shield_repaired"}],
	"shield_held": [{"type": "shield_held"}],
	"shield_held_large": [{"type": "shield_held", "at_least": {"size": 3}}],
	"slag_cooled": [{"type": "slag_cooled", "if": {"heat": 0}}],
	"wave_started": [{"type": "wave_started"}],
	"wave_beaten": [{"type": "wave_beaten"}],
	"person_died": [{"type": "person_died"}],
	"crew_ordered": [{"type": "crew_ordered"}],
	"crew_hurt": [{"type": "crew_hurt"}],
	"crew_saved_shelter": [{"type": "crew_saved", "if": {"reason": "shelter"}}],
	"run_survived": [{"type": "run_ended", "if": {"outcome": "survived"}}],
}


func _initialize() -> void:
	var errors := ErrorCounter.new()
	OS.add_logger(errors)
	await process_frame
	Settings.path = SETTINGS_FILE
	CommsDirector.enabled = true
	var tests: Array = get_script().get_script_method_list().map(func(method: Dictionary) -> String: return method.name)
	for test: String in tests.filter(func(name: String) -> bool: return name.begins_with("_test_")):
		var before := errors.count
		call(test)
		_check(errors.count == before, "%s has no errors" % test)
		_put_away()
		Settings.clear(CommsSection.SECTION)
	DirAccess.remove_absolute(SETTINGS_FILE)
	print("Failed comms checks: %d" % _failed)
	quit(1 if _failed else 0)


func _test_conditions() -> void:
	var rule := {"type": "slag", "if": {"heat": 0, "zone": null}, "at_least": {"size": 2}, "below": {"size": 4}}
	var event := {"type": "slag", "heat": 0, "zone": null, "size": 3}
	_check(CommsLines.fits(rule, event), "an event that meets everything fits")
	for change: Dictionary in [{"type": "x"}, {"heat": 1}, {"heat": "0"}, {"zone": 2}, {"size": 1}, {"size": 4}, {"size": null}]:
		_check(not CommsLines.fits(rule, event.merged(change, true)), "one with %s does not" % change)
	event.erase("zone")
	_check(not CommsLines.fits(rule, event), "nor does one that lacks a field")


func _test_cooldowns() -> void:
	_begin([_tally("b", "belt_cut"), _tally("b2", "belt_cut"), _tally("w", "wave_started"), _tally("s", "shield_held")])
	for cut in 5:
		_sim.hear("belt_cut")
	_wait(1)
	_check(_ids().size() == 1, "five cuts in a moment bring one line")
	_sim.hear("wave_started")
	_wait(1)
	_check(_heard.is_empty(), "another line does not follow at once")
	_wait(9)
	_check(_heard.is_empty(), "and what nobody said in time is dropped")
	_sim.hear("belt_cut")
	_wait(1)
	_check(_heard.is_empty(), "the same event rests longer than the banner")
	_sim.hear("shield_held")
	_wait(1)
	_check(_ids() == ["s"], "while another one may speak")
	_wait(25)
	_sim.hear("belt_cut")
	_wait(1)
	_check(_ids().size() == 1, "and later it speaks again")


func _test_priorities() -> void:
	_begin([_tally("b", "belt_cut"), _tally("w", "wave_started", {"priority": 2}), _tally("fog", ""), _tally("gale", "")],
			{"compounds": [{"id": "c", "states": ["in_wave", "in_fog"], "line": "fog"}, {"id": "d", "states": ["in_wave", "in_gale"], "line": "gale"}]})
	_sim.hear("belt_cut")
	_sim.hear("wave_started")
	_wait(1)
	_check(_ids() == ["w"], "of two in a moment, the more important one speaks")
	_sim.hear("weather_started", {"weather": "acid_fog"})
	_wait(1)
	_check(_heard.size() == 1 and _heard[0].id == "fog" and _heard[0].priority == 0, "two disasters at once do not wait")
	_heard.clear()
	_sim.hear("weather_started", {"weather": "gale"})
	_wait(1)
	_check(_heard.is_empty(), "but a third does not talk over them")
	_wait(9)
	_check(_ids() == ["gale"], "it waits for its turn")
	_sim.hear("wave_beaten")
	_sim.hear("wave_started")
	_wait(20)
	_check("fog" not in _ids(), "the same two rest for a while")


func _test_disasters_end() -> void:
	_begin([_tally("x", "")], {"compounds": [{"id": "c", "states": ["in_slagfall", "power_short"], "line": "x"}]})
	_sim.hear("power_short")
	_sim.hear("power_back")
	_phase("fall", 2)
	_wait(1)
	_check(_heard.is_empty(), "a disaster that is over does not count")
	_sim.hear("power_short")
	_wait(1)
	_check(_ids() == ["x"], "one during a fall does")


func _test_arrival_in_every_biome() -> void:
	var lines := [_tally("anywhere", "site_arrival")]
	for biome in BIOMES:
		lines.append(_tally("tally." + biome, "site_arrival", {"biome": biome}))
		lines.append(_crew("crew." + biome, "site_arrival", {"biome": biome}))
	for biome in BIOMES:
		_begin(lines, {}, biome)
		_wait(2.9)
		_check(_heard.is_empty(), "nobody speaks in the first seconds on %s" % biome)
		_wait(2.2)
		_check(_ids() == ["tally." + biome], "then Tally speaks of %s" % biome)
		_wait(8)
		_check(_ids() == ["crew." + biome], "and a crew after that")
		_wait(30)
		_check(_heard.is_empty(), "only once")
		_put_away()
	_begin(lines, {}, "")
	_wait(20)
	_check(_heard.is_empty(), "flat land has no arrival")
	_put_away()
	_begin(lines, {}, "canyon", true)
	_wait(20)
	_check(_heard.is_empty(), "nor has a run that goes on")


func _test_biome_weight() -> void:
	var lines := CommsLines.new({"lines": []})
	lines.random.seed = 7
	var options: Array[Dictionary] = [{"id": "a"}, {"id": "b"}, {"id": "c", "biome": null}, {"id": "here", "biome": "canyon"}]
	var local := 0
	for turn in 4000:
		local += int(lines.pick(options, "tally").id == "here")
	_check(absf(local / 40.0 - 40.0) < 3.0, "about 40 of 100 lines are about the land, not %s" % (local / 40.0))
	_begin([_tally("any", "belt_cut"), _tally("ice", "belt_cut", {"biome": "polar_ice"})])
	for turn in 10:
		_sim.hear("belt_cut")
		_wait(31)
	_check("ice" not in _ids(), "a line about other land is never said")


func _test_no_repeats() -> void:
	var lines := CommsLines.new({"lines": []})
	_check(lines.pick([] as Array[Dictionary], "tally").is_empty(), "nothing comes of nothing")
	var options: Array[Dictionary] = []
	for number in 30:
		options.append({"id": str(number)})
	var said: Array[String] = []
	for turn in 300:
		var id: String = lines.pick(options, "tally").id
		_check(id not in said.slice(-25), "none of the last 25 comes again")
		lines.remember("tally", id)
		said.append(id)
	_check(lines.pick(options.slice(0, 1), "crew").id == "0", "each speaker remembers only its own")
	for size: int in [1, 2, 3]:
		var few := options.slice(0, size)
		var last: Array = []
		for turn in 60:
			var id: String = lines.pick(few, "small").id
			_check(id not in last, "%d lines take turns" % size)
			lines.remember("small", id)
			last.append(id)
			last = last.slice(-size + 1) if size > 1 else []


func _test_ladder() -> void:
	_begin([_tally("one", ""), _tally("two", ""), _tally("three", "")],
			{"ladders": [{"id": "l", "event": "belt_cut", "window_seconds": 90, "tiers": ["one", "two", "three"]}]})
	for step: String in ["one", "two", "three", "one"]:
		_sim.hear("belt_cut")
		_wait(1)
		_check(_heard.size() == 1 and _heard[0].id == step, "the nagging comes to %s, not %s" % [step, _heard])
		_check(_heard.is_empty() or (_heard[0].priority == 1) == (step in ["two", "three"]), "only a repeated mistake is pressing")
		_heard.clear()
		_wait(31)
	_wait(91)
	_sim.hear("belt_cut")
	_wait(1)
	_check(_ids() == ["one"], "after 90 quiet seconds it starts again")
	for cut in 3:
		_wait(25)
		_sim.hear("belt_cut")
	_wait(1)
	_check(not _heard.is_empty() and _heard[0].id == "two", "mistakes that nobody remarked on keep it going")


func _test_banter() -> void:
	var pair := {"id": "p", "events": ["power_short"], "biome": null, "tally": "call", "crew": "answer"}
	var lines := [_tally("call", ""), _crew("answer", ""), _tally("other", "wave_started")]
	_begin(lines, {"banter": [pair, pair.merged({"id": "q", "biome": "polar_ice", "tally": "cold"}, true)]})
	_sim.hear("power_short")
	_wait(0.1)
	_check(_ids() == ["call"], "Tally begins")
	_wait(1.3)
	_check(_heard.is_empty(), "the crew takes a moment")
	_wait(0.8)
	_check(_heard.size() == 1 and _heard[0].id == "answer" and _heard[0].crew in [1, 2, 3] and _heard[0].banner, "and answers in the banner")
	_heard.clear()
	_wait(40)
	_sim.hear("power_short")
	_wait(3)
	_check(_heard.is_empty(), "banter has a longer rest")

	_put_away()
	_begin(lines, {"banter": [pair]})
	_sim.hear("power_short")
	_wait(0.1)
	var asked: int = _comms._reply.crew
	_heard.clear()
	for crew: Dictionary in _sim.state.crews:
		crew.health = 0 if crew.id == asked else 100
	_sim.advanced.emit(101)
	_wait(2.1)
	_check(_heard.size() == 1 and _heard[0].crew != asked, "another crew answers for one that went down")

	for ending: String in ["all down", "new run", "run over", "emergency"]:
		_put_away()
		_begin(lines + [_tally("alarm", "")], {"banter": [pair], "compounds": [{"id": "c", "states": ["in_fog", "in_gale"], "line": "alarm"}]})
		_sim.hear("power_short")
		_wait(0.1)
		_heard.clear()
		match ending:
			"all down":
				for crew: Dictionary in _sim.state.crews:
					crew.health = 0
				_sim.advanced.emit(101)
			"new run":
				_sim.started.emit(5)
			"run over":
				_sim.hear("run_ended", {"outcome": "pad_lost"})
			"emergency":
				_sim.hear("weather_started", {"weather": "acid_fog"})
				_sim.hear("weather_started", {"weather": "gale"})
		_wait(2.9)
		_check("answer" not in _ids(), "no answer comes after: %s" % ending)

	_put_away()
	_begin(lines, {"banter": [pair]})
	for crew: Dictionary in _sim.state.crews:
		crew.health = 0
	_sim.hear("power_short")
	_wait(3)
	_check(_heard.is_empty(), "Tally does not call when nobody can answer")


func _test_banter_for_every_biome() -> void:
	var lines: Array = []
	var pairs: Array = []
	for biome in BIOMES:
		lines.append_array([_tally("call." + biome, ""), _crew("answer." + biome, "")])
		pairs.append({"id": biome, "events": ["ambient_calm"], "biome": biome, "tally": "call." + biome, "crew": "answer." + biome})
	for biome in BIOMES:
		_begin(lines, {"banter": pairs}, biome)
		_wait(53)
		_check(_ids() == ["call." + biome, "answer." + biome], "small talk on %s" % biome)
		_put_away()


func _test_pause_and_room() -> void:
	_begin([_tally("b", "belt_cut"), _tally("w", "wave_started")])
	_has_room = false
	_sim.hear("belt_cut")
	_wait(3)
	_check(_heard.is_empty(), "a line without room is not said")
	_has_room = true
	_wait(0.1)
	_check(_ids() == ["b"], "it comes once there is room, and it cost nothing to wait")
	_wait(31)
	_has_room = false
	_sim.hear("belt_cut")
	_wait(7)
	_has_room = true
	_wait(1)
	_check(_heard.is_empty(), "but not when it is old")
	_sim.hear("belt_cut")
	_wait(0.1)
	_heard.clear()
	_sim.paused = true
	_sim.hear("wave_started")
	_wait(60)
	_check(_heard.is_empty(), "no time passes in a pause")


func _test_chatter() -> void:
	var lines := [_tally("b", "belt_cut"), _tally("land", "site_arrival", {"biome": "canyon"}), _tally("talk", "ambient_calm", {"priority": 4}),
			_tally("fog", ""), _tally("ten", "")]
	var rules := {"compounds": [{"id": "c", "states": ["in_wave", "in_fog"], "line": "fog"}],
			"milestones": [{"counter": "belts_cut", "at": 2, "line": "ten"}]}
	_begin(lines, rules)
	_wait(70)
	_check(_ids() == ["land", "talk"], "with Full, there is small talk in a calm")
	_put_away()

	Settings.write(CommsSection.SECTION, CommsSection.CHATTER, CommsSection.REDUCED)
	_begin(lines, rules)
	_wait(200)
	_check(_ids() == ["land"], "with Reduced, there is none")
	_sim.hear("belt_cut")
	_wait(40)
	_sim.hear("belt_cut")
	_wait(40)
	_check(_ids() == ["b", "ten"], "and everything rests twice as long")
	_put_away()

	Settings.write(CommsSection.SECTION, CommsSection.CHATTER, CommsSection.MINIMAL)
	_begin(lines, rules)
	_wait(60)
	_check(_ids() == ["land"], "with Minimal, Tally still greets a new site")
	_sim.hear("belt_cut")
	_wait(1)
	_check(_heard.is_empty(), "but says nothing of a cut belt")
	_sim.hear("belt_cut")
	_wait(1)
	_check(_ids() == ["ten"], "milestones stay")
	_sim.hear("wave_started")
	_sim.hear("weather_started", {"weather": "acid_fog"})
	_wait(1)
	_check(_ids() == ["fog"], "and so do emergencies")


func _test_milestones_and_ledger() -> void:
	_begin([_tally("ten", "")], {"milestones": [{"counter": "slag_cooled", "at": 10, "line": "ten"}]})
	for heat: int in [2, 1, 0]:
		for pile in 9:
			_sim.hear("slag_cooled", {"heat": heat})
	_wait(1)
	_check(_heard.is_empty() and _sim.ledger.count("slag_cooled") == 9, "only slag that is cold counts")
	_sim.hear("slag_cooled", {"heat": 0})
	_wait(1)
	_check(_ids() == ["ten"], "the tenth brings its line")
	_sim.hear("slag_cooled", {"heat": 0})
	_wait(40)
	_check(_heard.is_empty(), "once")

	var ledger := _sim.ledger
	_sim.hear("order_refused", {"reason": "not_enough_metal"})
	_sim.hear("order_refused", {"reason": "no_way_there"})
	_check(ledger.count("orders_refused") == 1, "a lack of metal is no refusal by a crew")
	_sim.hear("shield_held", {"size": 2})
	_sim.hear("shield_held", {"size": 3})
	_check(ledger.count("shields_held") == 2 and ledger.count("shields_held_large") == 1, "large pieces count on their own")
	_sim.hear("wave_started")
	_sim.hear("wave_beaten")
	_sim.hear("wave_started")
	for hit in 2:
		_sim.hear("enemy_hit_crew", {"crew": 1, "health": 0})
	_sim.hear("wave_beaten")
	_check(ledger.count("zero_casualty_waves") == 1 and ledger.count("waves_beaten") == 2, "a wave that puts a crew down is not clean")
	_check(ledger.count("crews_downed") == 1, "a crew goes down once")
	_sim.hear("audit_passed")
	_sim.hear("audit_failed")
	_sim.hear("audit_passed")
	_check(ledger.count("audits_in_a_row") == 1, "a failed audit ends the row")
	var copy := ledger.totals()
	copy.slag_cooled = 0
	_check(ledger.count("slag_cooled") == 11, "nobody can change the counts")

	ledger.save(SAVE, "5", 100)
	var other := RunLedger.new(EVENTS)
	var snapshot := {"seed": "5", "step": 100, "crews": []}
	other.restore(SAVE, snapshot)
	_check(other.totals().merged({"biome": ""}, true) == ledger.totals().merged({"biome": ""}, true), "the counts go on after a restart")
	_check(not other.partial and not other.wave_is_clean, "and nothing is missing")
	other.restore(SAVE, snapshot.merged({"step": 120}, true))
	_check(other.partial and other.count("slag_cooled") == 11, "a file from another moment is not complete")
	other.restore(SAVE, snapshot.merged({"seed": "6"}, true))
	_check(other.partial and other.count("slag_cooled") == 0, "the file of another run is not used")
	FileAccess.open(SAVE + RunLedger.ENDING, FileAccess.WRITE).store_string("{broken")
	other.restore(SAVE, snapshot)
	_check(other.partial and other.count("slag_cooled") == 0, "nor is a broken one")
	RunLedger.remove(SAVE)
	_check(not FileAccess.file_exists(SAVE + RunLedger.ENDING), "the file goes with its run")


func _test_crews() -> void:
	for run_seed: int in [0, 1, -7, 9223372036854775807]:
		var kinds := {}
		for crew: int in [1, 2, 3, 4]:
			kinds[CommsDirector.archetype(crew, run_seed)] = true
			_check(CommsDirector.archetype(crew, run_seed) == CommsDirector.archetype(crew, run_seed), "a crew stays as it is")
		_check(kinds.size() == 4, "four crews differ with seed %d" % run_seed)
	var lines: Array = []
	for kind in CommsDirector.ARCHETYPES:
		lines.append(_crew(kind, "crew_ordered", {"archetype": kind}))
	_begin(lines)
	for crew: int in [1, 2, 3]:
		_sim.hear("crew_ordered", {"crew": crew})
		_wait(0.1)
		_check(_heard.size() == 1 and _heard[0].crew == crew and _heard[0].bubble and not _heard[0].banner, "the crew that got the order answers")
		_check(_heard[0].id == CommsDirector.archetype(crew, 5), "in its own way")
		_heard.clear()
		_wait(31)


func _test_near_ones_speak() -> void:
	_begin([_crew("near", "belt_cut", {"needs": ["crew_nearby"]})])
	_sim.hear("belt_cut", {"x": 20000, "y": 1000})
	_wait(1)
	_check(_heard.size() == 1 and _heard[0].crew == 2, "the nearest crew speaks")
	_heard.clear()
	_wait(31)
	_sim.hear("belt_cut", {"x": 90000, "y": 1000})
	_wait(1)
	_check(_heard.is_empty(), "nobody speaks of what they cannot see")


func _test_rare_lines() -> void:
	_begin([_tally("rare", "wave_beaten", {"chance": 100, "needs": ["no_casualties"]}), _tally("usual", "wave_beaten"),
			_tally("close", "crew_saved_shelter", {"chance": 100, "needs": ["narrow_escape"]})])
	_sim.hear("wave_started")
	_sim.hear("wave_beaten")
	_wait(1)
	_check(_heard.size() == 1 and _heard[0].id == "rare" and _heard[0].priority == 2, "a rare line takes the place of the usual one")
	_heard.clear()
	_wait(31)
	_sim.hear("wave_started")
	_sim.hear("crew_hurt", {"crew": 1, "health": 0})
	_sim.hear("wave_beaten")
	_wait(1)
	_check(_ids() == ["usual"], "but not after somebody went down")
	_wait(31)
	_sim.hear("crew_arrived", {"crew": 2, "task": "shelter", "step": 70})
	_sim.hear("crew_saved", {"crew": 2, "reason": "shelter"})
	_wait(1)
	_check(_ids() == ["close"], "three seconds are a narrow escape")
	_wait(31)
	_sim.hear("crew_arrived", {"crew": 2, "task": "shelter", "step": 69})
	_sim.hear("crew_saved", {"crew": 2, "reason": "shelter"})
	_wait(1)
	_check(_heard.is_empty(), "more are not")


func _test_lines_with_conditions() -> void:
	_begin([_tally("never", "wave_started", {"waits_for": "a reason"}), _tally("mended", "shield_repaired", {"needs": ["shield_full"]}),
			_crew("land", "crew_ordered", {"events": ["crew_ordered", "ambient_calm"], "priorities": {"crew_ordered": 0}})])
	_sim.hear("wave_started")
	_wait(1)
	_check(_heard.is_empty(), "a line that waits for something is never said")
	_sim.state.shields = [{"id": 1, "health": 60, "max_health": 90}, {"id": 2, "health": 90, "max_health": 90}]
	_sim.hear("shield_repaired", {"shield": 1})
	_wait(1)
	_check(_heard.is_empty(), "a shield is not repaired before it is whole")
	# Both in one moment, as at four times the speed.
	_sim.hear("shield_repaired", {"shield": 1})
	_sim.hear("shield_repaired", {"shield": 2})
	_wait(1)
	_check(_ids() == ["mended"], "then it is")
	_sim.hear("crew_ordered", {"crew": 1})
	_wait(1)
	_check(_heard.size() == 1 and _heard[0].priority == 0, "a line can matter more for one event")
	_heard.clear()
	_sim.hear("wave_beaten")
	_wait(70)
	_check(_heard.size() == 1 and _heard[0].priority == 3, "than for another")


func _test_mourning() -> void:
	_begin([_tally("b", "belt_cut"), _crew("rest", "person_died", {"priority": 0})])
	_sim.hear("person_died", {"crew": 1})
	_wait(1)
	_check(_ids() == ["rest"], "a crew says goodbye")
	_sim.hear("belt_cut")
	_wait(40)
	_check(_heard.is_empty(), "and nobody jokes")
	_phase("warning", 3)
	_sim.hear("belt_cut")
	_wait(1)
	_check(_ids() == ["b"], "until the next warning")


func _test_jokes_off() -> void:
	_begin([_tally("b", "belt_cut"), _crew("c", "belt_cut"), _tally("land", "site_arrival", {"biome": "canyon"}),
			_tally("w", "wave_started"), _tally("honest", "wave_started", {"sincere": true})])
	_comms.joke_percent = func() -> int: return 0
	_wait(20)
	_sim.hear("belt_cut")
	_wait(1)
	_check(_ids() == ["c"], "a player who wants no jokes from Tally still hears the crews")
	_sim.hear("wave_started")
	_wait(1)
	_check(_ids() == ["honest"], "and what Tally means")


func _test_end_of_a_run() -> void:
	_begin([_tally("won", "run_survived"), _tally("b", "belt_cut")])
	_sim.hear("belt_cut")
	_wait(0.1)
	_heard.clear()
	var before := _silences
	_sim.hear("run_ended", {"outcome": "survived"})
	_sim.paused = true
	_wait(0.1)
	_check(_silences == before + 1 and _ids() == ["won"], "the end clears the screen, and has the last word")
	_wait(200)
	_check(_heard.is_empty(), "then it is quiet")


func _test_moments_of_its_own() -> void:
	_begin([_tally("half", "half_way"), _tally("in", "all_sheltered")])
	for fall: int in [3, 4, 5, 6]:
		_phase("calm", fall)
		_wait(1)
		_check(_ids() == (["half"] if fall == 5 else []), "half of 8 falls are over as calm %d begins" % fall)
		_wait(40)
	_phase("warning", 6)
	_sim.hear("crew_arrived", {"crew": 1, "task": "shelter"})
	_wait(1)
	_check(_heard.is_empty(), "not everybody is in yet")
	for crew: Dictionary in _sim.state.crews:
		crew.task = "shelter"
	_sim.hear("crew_arrived", {"crew": 3, "task": "shelter"})
	_wait(1)
	_check(_ids() == ["in"], "now they are")


func _test_story_gives_way() -> void:
	_begin([_tally("land", "site_arrival", {"biome": "canyon"}), _tally("won", "run_survived")])
	var taken := func(speaker: String, event: String, facts := {}) -> bool:
		return _comms.takes_over({"speaker": speaker, "event": event, "facts": facts})
	_check(taken.call("flint", "ordered_move"), "crews answer orders here")
	_check(not taken.call("flint", "ordered_grieving") and not taken.call("flint", "crew_hurt", {"down": "yes"}), "but not in mourning or when down")
	_check(taken.call("tally", "run_opened"), "a greeting on known land takes the place of the opening")
	_check(not taken.call("tally", "pad_damaged", {"cover": "none"}), "the reports stay")
	_check(taken.call("tally", "run_ended", {"outcome": "survived"}) and not taken.call("tally", "run_ended", {"outcome": "pad_lost"}), "a lost outpost keeps its words")
	_sim.land = ""
	_check(not taken.call("tally", "run_opened"), "and so does the opening on flat land")


## Everything that ships, in a real run. Only checks what must hold whatever the lines are.
func _test_real_run() -> void:
	var sim := SimLink.new()
	sim.save_path = SAVE
	_comms = CommsDirector.new()
	_comms.random.seed = 3
	var rules := CommsLines.read_file()
	if rules.is_empty():
		rules = {"events": EVENTS, "lines": EVENTS.keys().map(func(event: String) -> Dictionary: return _tally(event, event))}
	_comms.watch(sim, rules)
	var said: Array[Dictionary] = []
	_comms.line_said.connect(func(line: Dictionary) -> void: said.append(line))
	_check(sim.start(6) == "", "a real run starts")
	sim.set_paused(false)
	var checksum := sim.checksum()
	_check(checksum != "", "with a checksum")
	var steps := 0
	while not sim._over and steps < 60000:
		sim._report(sim._sim.advance(10))
		sim.advanced.emit(sim.step())
		_comms.tick(1.0)
		steps += 10
	_check(sim._over, "it ends")
	_check(sim.ledger.totals().biome == "" or sim.ledger.totals().biome in BIOMES, "its land is known")
	for line in said:
		_check(FileAccess.file_exists(CommsLines.FILE) == (line.text != line.id), "%s has words" % line.id)
	_check(said.size() > 3, "somebody speaks")
	# The same run again, with nobody listening.
	var alone: Object = sim.make_sim.call()
	_check((alone.start_on_land(6) if Looks.land else alone.start(6)) == "", "the run can be played again")
	for step in steps / 10:
		alone.advance(10)
	_check(alone.checksum() == sim.checksum(), "what is said changes nothing in a run")
	print("A run of %d steps had %d lines" % [steps, said.size()])
	_comms.free()
	_comms = null
	sim.free()
	RunLedger.remove(SAVE)


func _begin(lines: Array, rules := {}, land := "canyon", is_continued := false) -> void:
	_has_room = true
	_sim = FakeLink.new()
	_sim.land = land
	_sim.was_continued = is_continued
	_sim.state = {"seed": "5", "step": 100, "phase": "calm", "fall": 1, "last_fall": 8, "crews": []}
	for id: int in [1, 2, 3]:
		_sim.state.crews.append({"id": id, "name": "Crew", "health": 100, "task": "idle", "x": id * 10000, "y": 0, "target_x": id * 10000, "target_y": 0})
	_comms = CommsDirector.new()
	_comms.random.seed = 11
	_comms.joke_percent = func() -> int: return 100
	_comms.can_show = func(_line: Dictionary) -> bool: return _has_room
	_comms.line_said.connect(func(line: Dictionary) -> void: _heard.append(line))
	_comms.silenced.connect(func() -> void: _silences += 1)
	_comms.watch(_sim, {"events": EVENTS, "lines": lines}.merged(rules), PACE)
	_sim.started.emit(5)
	_heard.clear()


func _put_away() -> void:
	if _comms != null:
		_comms.free()
		_sim.free()
		_comms = null
	_heard.clear()


func _wait(seconds: float) -> void:
	for tenth in roundi(seconds * 10.0):
		_comms.tick(0.1)


func _phase(name: String, fall: int) -> void:
	_sim.hear("phase_started", {"phase": name, "fall": fall, "ends_at_step": 0})


## What was said since the last look.
func _ids() -> Array:
	var ids := _heard.map(func(line: Dictionary) -> String: return line.id)
	_heard.clear()
	return ids


func _tally(id: String, event: String, more := {}) -> Dictionary:
	return {"id": id, "speaker": "tally", "events": [event], "priority": 3, "archetype": null, "biome": null, "world_bubble": false}.merged(more, true)


func _crew(id: String, event: String, more := {}) -> Dictionary:
	return {"id": id, "speaker": "crew", "events": [event], "priority": 3, "archetype": "any", "biome": null, "world_bubble": true}.merged(more, true)


func _check(ok: bool, what: String) -> void:
	if not ok:
		_failed += 1
		printerr("FAILED: " + what)
