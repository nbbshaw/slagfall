extends SceneTree
## Checks the story lines, how they are chosen, and what the player sees of them.
## Run: godot --headless --path game --script res://scripts/tests/story_tests.gd

const BLANKS: Array[String] = ["crew", "seconds", "amount", "name", "words"]
## The longest line that fits, in letters. Crew replies hang over the map, so they are short.
const LONGEST_REPLY := 40
const LONGEST_CLAIM := 100

var _failed := 0
var _rules: Dictionary
var _sim: FakeLink
var _reader: StoryReader
var _opening: Label
var _above: Label
var _below: Label
var _reply: Label
var _crew: Node3D


## Lets a test send any event.
class FakeLink:
	extends SimLink
	## What the snapshot says besides the names of the crews.
	var state := {}
	func steps_per_second() -> int: return 10
	func snapshot() -> Dictionary:
		return {"crews": [{"id": 1, "name": "Flint"}, {"id": 2, "name": "Ember"}, {"id": 9, "name": "Tongs"}]}.merged(state, true)
	func hear(type: String, fields := {}) -> void:
		event_received.emit({"type": type, "step": 100}.merged(fields, true))
	func phase(name: String, fall: int) -> void:
		hear("phase_started", {"phase": name, "fall": fall, "ends_at_step": 0})


## Counts errors, so that a broken script cannot pass by stopping early.
class ErrorCounter:
	extends Logger
	var count := 0
	func _log_error(_function: String, _file: String, _line: int, _code: String, _rationale: String,
			_editor_notify: bool, _error_type: int, _backtraces: Array[ScriptBacktrace]) -> void:
		count += 1


func _initialize() -> void:
	var errors := ErrorCounter.new()
	OS.add_logger(errors)
	await process_frame
	_rules = JSON.parse_string(FileAccess.get_file_as_string(StoryLines.FILE))
	_test_switched_off()
	StoryLines.load_words()
	_test_files()
	_test_people()
	_test_no_repeats()
	_test_jokes()
	_test_blanks_and_ties()
	_set_up_reader()
	_test_first_fall()
	_test_door()
	_test_claims()
	_test_late_claims()
	_test_machine_claims()
	_test_machines_in_a_continued_run()
	_test_run_end()
	_test_continued_run()
	_test_carrying()
	_test_crew_replies()
	await _test_replies_wait_while_paused()
	_test_languages()
	_test_real_run()
	_check(errors.count == 0, "no errors, not %d" % errors.count)
	print("Failed story checks: %d" % _failed)
	quit(1 if _failed else 0)


func _test_switched_off() -> void:
	_check(StoryLines.from_file().enabled, "the game ships with the story on")
	var sim := FakeLink.new()
	var reader := StoryReader.new()
	reader.below_report = Label.new()
	reader.watch(sim, StoryLines.new(_rules.merged({"enabled": false}, true)))
	_check(not reader.below_report.visible, "its label stays hidden while it is off")
	_check(sim.event_received.get_connections().is_empty(), "it listens to nothing while it is off")
	_check(tr("tally.run_opened.1") == "tally.run_opened.1", "it loads no words while it is off")
	reader.below_report.free()
	reader.free()
	sim.free()


func _test_files() -> void:
	var words := {}
	var file := FileAccess.open("res://text/voices.csv", FileAccess.READ)
	_check(file.get_csv_line().slice(0, 2) == PackedStringArray(["keys", "en"]), "the words start with keys and English")
	while not file.eof_reached():
		var row := file.get_csv_line()
		if row.size() < 2:
			continue
		_check(row[0] not in words, "%s is there once" % row[0])
		words[row[0]] = row[1]
	var used := {}
	for pool: Dictionary in _rules.pools:
		for key: String in pool.lines + ([pool.plain] if pool.has("plain") else []):
			used[key] = true
			_check(key in words, "%s has words" % key)
			_check(tr(key) == words.get(key), "%s reaches the game unharmed" % key)
	var blank := RegEx.create_from_string("\\{(.*?)\\}")
	for pool: Dictionary in _rules.pools:
		for found in blank.search_all(words.get(pool.get("plain", ""), "")):
			_check(pool.lines.all(func(key: String) -> bool: return found.get_string() in words[key]),
					"%s needs nothing that the jokes do not" % pool.plain)
	for key: String in words:
		_check(key in used or key == "story.reply", "%s belongs to a moment" % key)
		var longest := LONGEST_CLAIM if key.begins_with("tally.") else LONGEST_REPLY
		var filled: String = words[key] if key.begins_with("tally.") else words[key].replace("{crew}", "Anchor 2")
		_check(filled.length() <= longest, "%s fits in %d letters" % [key, longest])
		for found in blank.search_all(words[key]):
			_check(found.get_string(1) in BLANKS, "%s only has blanks that the game fills" % key)


## The game stores a person as places in these lists, so the numbers must have no gaps.
func _test_people() -> void:
	var counts := {}
	var words := {}
	var file := FileAccess.open("res://text/people.csv", FileAccess.READ)
	file.get_csv_line()
	while not file.eof_reached():
		var row := file.get_csv_line()
		if row.size() < 2:
			continue
		var key := row[0].split(".")
		_check(key[1] + row[1] not in words, "%s is there once" % row[1])
		words[key[1] + row[1]] = true
		if key[1] not in ["given", "family", "job", "reason", "habit"]:
			continue
		counts[key[1]] = counts.get(key[1], 0) + 1
		_check(key[2] == str(counts[key[1]]), "%s comes in order" % row[0])
	for list: Array in [["given", 40], ["family", 40], ["job", 20], ["reason", 12], ["habit", 16]]:
		_check(counts.get(list[0], 0) >= list[1], "no %s was taken away" % list[0])


func _test_no_repeats() -> void:
	var lines := StoryLines.new({"pools": [_pool("a", 1, ["x", "y", "z"])]})
	var last := ""
	for turn in 20:
		var seen := {}
		for count in 3:
			var key: String = lines.pick([_moment("a")], 1).key
			_check(key != last, "no line comes twice in a row")
			last = key
			seen[key] = true
		_check(seen.size() == 3, "every line is used before one comes back")
	lines = StoryLines.new({"pools": [_pool("a", 1, ["x"]).merged({"once_per_run": true, "from_fall": 2})]})
	_check(lines.pick([_moment("a")], 1).is_empty(), "a line can wait for a later fall")
	_check(lines.pick([_moment("a")], 2).key == "x", "and then be said")
	_check(lines.pick([_moment("a")], 3).is_empty(), "but only once in a run")
	lines.start_run()
	_check(lines.pick([_moment("a")], 3).key == "x", "and again in the next run")

	lines = StoryLines.new({"pools": [_pool("a", 1, ["x"]).merged({"rest_falls": 2}), _pool("b", 2, ["y"])]})
	var said := range(2, 9).map(func(fall: int) -> String:
		return lines.pick([_moment("a"), _moment("b")], fall).get("key", ""))
	_check(said == ["x", "", "", "x", "", "", "x"], "a line can rest for two falls, and nothing fills the gap: %s" % [said])
	lines.start_run()
	_check(not lines.pick([_moment("a")], 2).is_empty(), "a new run ends the rest")


func _test_jokes() -> void:
	var percent := [0]
	var lines := StoryLines.new({"pools": [_pool("a", 1, ["joke"]).merged({"plain": "fact"}), _pool("b", 1, ["always"])]})
	lines.joke_percent = func() -> int: return percent[0]
	var jokes := func() -> int:
		return range(1, 101).filter(func(fall: int) -> bool: return lines.pick([_moment("a")], fall).key == "joke").size()
	for share: int in [0, 5, 75, 100]:
		percent[0] = share
		_check(jokes.call() == share, "%d of 100 falls are told with a joke" % share)
	percent[0] = 0
	_check(lines.pick([_moment("b")], 1).key == "always", "a line without a plain one stays")
	for pool: Dictionary in _rules.pools:
		if pool.event in ["death", "carrying_started"] or pool.get("when", {}).get("reason") == "crew_down":
			_check(not pool.has("plain"), "%s never jokes, so the setting leaves it alone" % pool.event)


## The reader hears about taps that ordered nothing.
func _test_door() -> void:
	_sim.state = {"phase": "calm", "pad": {"x": 0, "y": 0, "radius": 10}}
	_sim.started.emit(1)
	var knock := func(from: int, apart := 500, at := Vector2i(3, 3)) -> String:
		var said := ""
		for tap in StoryReader.KNOCKS:
			said += _reader.answer_tap(at, from + tap * apart)
		return said
	_check(knock.call(0) == "", "a new player who taps the outpost gets no joke")
	_sim.phase("warning", 2)
	_check(knock.call(10000, 1500) == "", "slow taps do not ask for the door")
	_check(knock.call(30000, 500, Vector2i(30, 0)) == "", "nor do taps beside the outpost")
	_sim.state.phase = "warning"
	_check(knock.call(50000) == "", "nor taps in a warning")
	_sim.state.phase = "calm"
	_reader._lines.joke_percent = func() -> int: return 0
	_check(knock.call(70000) == "", "nor taps by a player who wants no jokes")
	_reader._lines.joke_percent = func() -> int: return 100
	_check("The door?" in knock.call(90000), "quick taps on it in a calm do")
	_check(knock.call(110000) == "", "but only once in a run")
	_sim.state = {}


func _test_blanks_and_ties() -> void:
	var seconds := "tally.pad_damaged.setting_up.1"
	var lines := StoryLines.new({"pools": [
		_pool("a", 1, [seconds]), _pool("b", 2, ["first"]), _pool("c", 2, ["second"])]})
	_check(lines.pick([_moment("c"), _moment("b"), _moment("a")], 1).key == "first",
			"a line with an unknown number is passed over, and a tie goes to the first in the file")
	var line := lines.pick([_moment("b"), _moment("a", {"seconds": 4})], 1)
	_check(line.key == seconds, "the lowest rank wins")
	_check("was 4 s from ready" in StoryLines.words(line), "blanks are filled in")


func _set_up_reader() -> void:
	_sim = FakeLink.new()
	_reader = StoryReader.new()
	_opening = Label.new()
	_above = Label.new()
	_below = Label.new()
	_reply = Label.new()
	_crew = Node3D.new()
	var over_map := Control.new()
	over_map.set_anchors_preset(Control.PRESET_FULL_RECT)
	over_map.add_child(_reply)
	for node: Node in [_sim, _reader, _opening, _above, _below, over_map, _crew]:
		root.add_child(node)
	_reader.reply = _reply
	_reader.opening = _opening
	_reader.above_report = _above
	_reader.below_report = _below
	_reader.crew_node = func(_id: int) -> Node3D: return _crew
	var lines := StoryLines.new(_rules.merged({"enabled": true}, true))
	lines.joke_percent = func() -> int: return 100
	_reader.watch(_sim, lines)


func _test_first_fall() -> void:
	_sim.started.emit(1)
	_check("one kettle" in _opening.text and _opening.visible, "a run opens with a line")
	_order("move")
	_check(not _opening.visible, "which goes at the first order")
	for harm: Array in [["", "Everyone is here. I counted"], ["shield_failed", "lost some paint"], ["crew_hurt", "injuries"]]:
		_sim.started.emit(1)
		_sim.phase("warning", 1)
		_check(not _opening.visible, "or at the first warning")
		if harm[0] == "crew_hurt":
			_hurt_crew(1, 50)
		elif harm[0] != "":
			_sim.hear(harm[0], {"shield": 1})
		_sim.phase("salvage", 1)
		_check(harm[1] in _above.text, "the first report fits what happened: " + _above.text)
		_check(not _below.visible, "and has no claim")
		_sim.phase("calm", 2)
		_check(not _below.visible, "nor a late one")


func _test_claims() -> void:
	_start_fall()
	_sim.hear("shield_placed", {"shield": 1, "ready_at_step": 131})
	_hurt_crew(1, 50)
	_sim.hear("pad_damaged", {"zone": 1, "size": 1, "cover": "setting_up", "shield": 1})
	_check(not _below.visible, "a claim waits for the report")
	_sim.phase("salvage", 2)
	_check(_below.text == "Claim: outpost. Cause: the shield was 4 s from ready. The slag was on time.",
			"the pad comes before a crew, with the real cause: " + _below.text)
	_sim.phase("calm", 3)
	_check("outpost" in _below.text, "one fall gets one claim")
	_sim.phase("warning", 3)
	_check(not _below.visible, "a warning clears it away")

	_start_fall()
	_sim.hear("zone_forecast", {"zone": 1, "likely_size": 1})
	_hurt_crew(1, 50, 2)
	_sim.phase("salvage", 2)
	_check(_below.text.begins_with("Claim: injuries, Flint.") and "forecast was mine" in _below.text,
			"Tally owns up to a wrong forecast: " + _below.text)
	for told: Array in [[{"kind": "shower", "hidden_size": 4}, false], [{"kind": "hammer"}, true]]:
		_sim.started.emit(1)
		_sim.hear("fall_announced", told[0])
		_sim.phase("warning", 2)
		_sim.hear("zone_forecast", {"zone": 1, "likely_size": 1})
		_hurt_crew(1, 50, 4)
		_sim.phase("salvage", 2)
		_check(("forecast was mine" in _below.text) == told[1], "only what was announced was forecast: " + _below.text)

	_start_fall()
	_sim.hear("shield_failed", {"shield": 1})
	_sim.phase("salvage", 2)
	_check("one shield" in _below.text, "a broken shield alone is a claim")


func _test_late_claims() -> void:
	for metal: Array in [[5, 4, "Claim: 5 rare metal"], [4, 5, "Nothing to claim"]]:
		_start_fall()
		_sim.hear("slag_landed", {"pile": 7})
		_sim.hear("metal_gathered", {"crew": 1, "pile": 7, "metal": 0, "rare_metal": metal[1]})
		_sim.hear("metal_gathered", {"crew": 1, "pile": 2, "metal": 0, "rare_metal": 50})
		_sim.phase("salvage", 2)
		_check(not _below.visible, "it is too early to say what will be lost")
		_sim.hear("slag_cooled", {"pile": 7, "heat": 0, "rare_metal": 0, "rare_metal_lost": metal[0]})
		_sim.phase("calm", 3)
		_check(metal[2] in _below.text, "cooling took %d of 9: %s" % [metal[0], _below.text])
	_start_fall()
	_sim.hear("slag_landed", {"pile": 7})
	_sim.hear("slag_landed", {"pile": 8})
	_sim.hear("metal_gathered", {"crew": 1, "pile": 7, "metal": 0, "rare_metal": 9})
	_sim.hear("slag_cooled", {"pile": 8, "heat": 0, "rare_metal": 0, "rare_metal_lost": 6})
	_sim.phase("calm", 3)
	_check("Nothing to claim" in _below.text, "metal gathered before it cools counts as saved")
	for event in StoryMoments.OTHER_LOSSES + StoryMoments.OTHER_HARM:
		_start_fall()
		_sim.hear(event, {"health": 90}.merged({"crew": 1} if event in StoryMoments.OTHER_HARM else {}))
		_sim.phase("salvage", 2)
		_sim.phase("calm", 3)
		_check("Nothing to claim" not in _below.text, "Tally does not say that nothing was lost after " + event)
	_start_fall()
	_sim.hear("shield_failed", {"shield": 1})
	_sim.hear("enemy_hit_crew", {"enemy": 1, "crew": 1, "health": 90})
	_sim.phase("salvage", 2)
	_sim.phase("calm", 3)
	_check(not _below.visible, "nor that nobody else was hurt")


func _test_machine_claims() -> void:
	for claim: Array in [["pad", 9, "outpost"], ["crew", 0, "injuries, Flint"], ["building", 0, "building damage"],
			["fighter", 0, "guard rig loss"]]:
		var hit := _sim.hear.bind("enemy_hit_" + claim[0], {"enemy": 1, "crew": 1, "building": 1, "fighter": 1, "health": claim[1]})
		_start_fall()
		hit.call()
		_sim.phase("salvage", 2)
		_check("Claim: %s. Cause: machines" % claim[2] in _below.text, "machines are a cause: " + _below.text)
		_start_fall()
		_sim.phase("salvage", 2)
		_sim.phase("calm", 3)
		hit.call()
		_sim.phase("warning", 3)
		_sim.phase("salvage", 3)
		_check("Claim: " + claim[2] in _below.text, "also for a wave in the calm before: " + _below.text)
		_sim.phase("warning", 4)
		_sim.phase("salvage", 4)
		_check(not _below.visible, "but only once: " + _below.text)
	_start_fall()
	_sim.hear("enemy_hit_crew", {"enemy": 1, "crew": 1, "health": 90})
	_sim.phase("salvage", 2)
	_check(not _below.visible, "a scratch is no claim")
	for health: int in [0, 90]:
		_start_fall()
		_sim.hear("fighter_hurt", {"fighter": 1, "zone": 1, "size": 1, "health": health, "cover": "none", "shield": null})
		if health == 0:
			_sim.hear("fighter_lost", {"fighter": 1})
		_sim.phase("salvage", 2)
		_check(("Claim: guard rig loss. Cause: slag" in _below.text) == (health == 0),
				"only a guard rig that is gone for good is a claim: " + _below.text)
		_sim.phase("calm", 3)
		_check(("Nothing to claim" in _below.text) == (health == 90), "one that mends is no loss: " + _below.text)


func _test_machines_in_a_continued_run() -> void:
	for phase: String in ["salvage", "calm"]:
		_continue_run(phase, 3)
		if phase == "salvage":
			_sim.hear("enemy_hit_crew", {"enemy": 1, "crew": 1, "health": 0})
			_sim.phase("calm", 4)
		else:
			_sim.hear("enemy_hit_crew", {"enemy": 1, "crew": 1, "health": 0})
		_sim.phase("warning", 4)
		_sim.phase("salvage", 4)
		_check("Cause: machines" in _below.text, "a hit after continuing in the %s counts: %s" % [phase, _below.text])
	for waves: bool in [true, false]:
		for phase: String in ["salvage", "calm", "warning"]:
			_continue_run(phase, 3)
			if waves:
				_sim.state.waves = {}
				_sim.started.emit(1)
			if phase != "warning":
				_sim.phase("warning", 4)
			_sim.phase("salvage", 4)
			_sim.phase("calm", 5)
			_check(("Nothing to claim" in _below.text) == not waves,
					"what machines did before a save in the %s is unknown: %s" % [phase, _below.text])
			_sim.phase("warning", 5)
			_sim.phase("salvage", 5)
			_sim.phase("calm", 6)
			_check(("Nothing to claim" in _below.text) == waves, "and only for one fall: " + _below.text)
	_sim.was_continued = false
	_sim.state = {}


func _test_run_end() -> void:
	for end: Array in [
		["pad_lost", "I have counted twice"],
		["survived", "I am deleting it"],
		["not_secured", "still not ours"],
	]:
		_start_fall()
		_hurt_crew(1, 50)
		_sim.phase("salvage", 2)
		_sim.hear("run_ended", {"outcome": end[0], "fall": 2})
		_check(end[1] in _below.text, "the end replaces every other line: " + _below.text)


func _test_continued_run() -> void:
	for phase: String in ["fall", "salvage"]:
		for fall: int in [1, 2]:
			_continue_run(phase, fall)
			_check(not _opening.visible, "a continued run does not open again")
			if phase == "fall":
				_sim.phase("salvage", fall)
			_sim.phase("calm", fall + 1)
			_check(not _above.visible and not _below.visible, "Tally claims nothing about a fall it half saw")
			_sim.phase("warning", fall + 1)
			_hurt_crew(1, 50)
			_sim.phase("salvage", fall + 1)
			_check(not _above.visible and _below.visible, "the next fall gets a claim, not a first report")

	_continue_run("warning", 2)
	_sim.hear("pad_damaged", {"zone": 1, "size": 1, "cover": "setting_up", "shield": 1})
	_sim.phase("salvage", 2)
	_check("was 4 s from ready" in _below.text, "a shield placed before the save is known: " + _below.text)
	_continue_run("warning", 2)
	_hurt_crew(1, 50, 2)
	_sim.phase("salvage", 2)
	_check("forecast was mine" in _below.text, "so is the forecast: " + _below.text)
	_sim.state.phase = "warning"
	_sim.state.zones = [{"zone": 1, "likely_size": 1}]
	_sim.state.next_fall = {"kind": "shower", "hidden_size": 4}
	_sim.started.emit(1)
	_hurt_crew(1, 50, 4)
	_sim.phase("salvage", 2)
	_check(_below.visible and "forecast was mine" not in _below.text, "and a huge piece that was announced")
	_continue_run("calm", 2)
	var recovered := _sim.hear.bind("crew_recovered", {"crew": 1, "rare_metal_paid": 30})
	_check(_reply_to(recovered) == "Flint's up. Where were we?", "so is a crew that was down")
	_sim.was_continued = false
	_sim.state = {}
	_sim.started.emit(1)
	_check(_opening.visible, "a new run after it opens with a line")


func _test_carrying() -> void:
	_start_fall()
	_sim.phase("salvage", 1)
	_sim.phase("calm", 2)
	_sim.hear("carrying_started")
	_check("a crew carries it home" in _below.text, "Tally says that metal must be carried: " + _below.text)
	_sim.phase("warning", 2)
	_check(not _below.visible, "until the next warning")


func _test_crew_replies() -> void:
	_start_fall()
	for task: String in ["move", "gather", "shelter", "repair_pad", "repair_shield"]:
		_check(_reply_to(_order.bind(task)) != "", "a crew answers the order to " + task)
	var hired: Array[String] = []
	for order in 2:
		hired.append(_reply_to(_sim.hear.bind("crew_ordered", {"crew": 9, "task": "move"})))
	_check("Tongs, moving. Watching the sky." in hired, "a hired crew has a voice and its own name: %s" % [hired])
	_check(_reply_to(_sim.hear.bind("crew_saved", {"crew": 1, "reason": "shelter"})) == "",
			"a sheltering crew does not thank a shield")
	var grieves := {"crew": 1, "person": 1, "reason": "shelters"}
	_check(_reply_to(_sim.hear.bind("crew_grieves", grieves)) == "", "a crew says goodbye in silence")
	grieves.reason = "sent_out"
	_order("move")
	_check(_reply_to(_sim.hear.bind("crew_grieves", grieves)) == "We'll go. We don't like it.",
			"but says so when it is sent out")
	var second := _sim.hear.bind("crew_saved", {"crew": 2, "reason": "shield"})
	_check(_reply_to(second) == "" and _reply.visible, "nor does good news talk over another crew")
	_sim.started.emit(1)
	_check(_reply_to(_sim.hear.bind("crew_saved", {"crew": 1, "reason": "shield"})) != "", "a saved crew does")
	_check(_reply_to(_sim.hear.bind("crew_saved", {"crew": 1, "reason": "shield"})) == "", "once in each fall")
	var recovered := _sim.hear.bind("crew_recovered", {"crew": 1, "rare_metal_paid": 0})
	_check(_reply_to(_hurt_crew.bind(1, 50)) in _words("flint", "crew_hurt", "no"), "a standing crew says so")
	_check(_reply_to(recovered) == "", "healing scratches is not news")
	_check(_reply_to(_hurt_crew.bind(1, 0)) in _words("flint", "crew_hurt", "yes"), "a crew that is down says so")
	_check(_reply_to(recovered) == "Flint's up. Where were we?", "coming back is news")
	for event in StoryMoments.OTHER_HARM:
		_check(_reply_to(_sim.hear.bind(event, {"crew": 1, "health": 10})) == "", "a crew does not repeat itself")
		var down := _sim.hear.bind(event, {"crew": 1, "health": 0})
		_check(_reply_to(down) in _words("flint", "crew_hurt", "yes"), "but says when it is down after " + event)
		_check(_reply_to(down) == "", "once")
		_check(_reply_to(recovered) == "Flint's up. Where were we?", "and when it is back")
	_check(StoryReader._with_name("Flint", "That one landed.") == "Flint: That one landed.", "a listener hears who talks")
	_check(StoryReader._with_name("Flint", "Flint's hit.") == "Flint's hit.", "but not twice")


func _test_replies_wait_while_paused() -> void:
	_sim.pace_changed.emit(true, 1)
	var timer := _reader._reply_timer
	var left := timer.time_left
	for frame in 5:
		await process_frame
	_check(timer.time_left == left, "a reply stays while the game is paused")
	_sim.pace_changed.emit(false, 1)
	_check(not timer.paused, "and its time runs on afterwards")
	timer.timeout.emit()
	_check(not _reply.visible, "then it goes")
	_order("move")
	_sim.started.emit(1)
	_check(not _reply.visible, "a new run starts without old replies")


func _test_languages() -> void:
	var other := Translation.new()
	other.locale = "de"
	other.add_message("tally.run_opened.1", "Alle da.")
	TranslationServer.add_translation(other)
	var before := TranslationServer.get_locale()
	_sim.started.emit(1)
	TranslationServer.set_locale("de")
	root.propagate_notification(Node.NOTIFICATION_TRANSLATION_CHANGED)
	_check(_opening.text == "Alle da.", "a line on screen changes with the language, not " + _opening.text)
	_check(tr("tally.death.1").begins_with("Claim:"), "a line without a translation is in English")
	TranslationServer.set_locale(before)
	TranslationServer.remove_translation(other)


## Plays whole runs on the real simulation, to catch events that are not as expected here.
func _test_real_run() -> void:
	var sim := SimLink.new()
	root.add_child(sim)
	sim.set_process(false)
	_reader.watch(sim, StoryLines.new(_rules.merged({"enabled": true}, true)))
	var said := {}
	for run_seed in 10:
		_check(sim.start(run_seed) == "", "the real simulation starts")
		while sim.snapshot().outcome == null:
			var now := sim.snapshot()
			for crew: Dictionary in now.crews:
				if crew.health > 0 and not now.piles.is_empty():
					sim.send({"type": "gather", "crew": crew.id, "pile": now.piles[-1].id})
			for step in 100:
				sim._report(sim._sim.advance(1))
				for label: Label in [_opening, _above, _below]:
					if label.visible:
						said[label.text] = true
						_check("{" not in label.text and label.text != "", "a finished line: " + label.text)
		_check(_below.visible, "the run ends with a line")
	_check(said.size() > 5, "real runs give Tally something to say, not just %s" % [said.keys()])
	print("Tally said:\n  " + "\n  ".join(said.keys()))
	sim.queue_free()


func _start_fall() -> void:
	_sim.started.emit(1)
	_sim.phase("warning", 2)


func _continue_run(phase: String, fall: int) -> void:
	_sim.was_continued = true
	_sim.state = {
		"phase": phase, "fall": fall,
		"crews": [{"id": 1, "name": "Flint", "health": 0}],
		"zones": [{"zone": 1, "likely_size": 1}] if phase == "warning" else [],
		"shields": [{"id": 1, "ready_at_step": 131}],
	}
	_sim.started.emit(1)


func _order(task: String) -> void:
	_sim.hear("crew_ordered", {"crew": 1, "task": task})


func _hurt_crew(crew: int, health: int, size := 1) -> void:
	_sim.hear("crew_hurt", {"crew": crew, "zone": 1, "size": size, "health": health, "cover": "none", "shield": null})


func _reply_to(happening: Callable) -> String:
	_reply.text = ""
	happening.call()
	return _reply.text


func _words(speaker: String, event: String, down: String) -> Array:
	for pool: Dictionary in _rules.pools:
		if pool.speaker == speaker and pool.event == event and pool.when.get("down") == down:
			return pool.lines.map(func(key: String) -> String: return tr(key).format({"crew": "Flint"}))
	return []


func _pool(event: String, rank: int, lines: Array) -> Dictionary:
	return {"speaker": "tally", "event": event, "rank": rank, "lines": lines}


func _moment(event: String, blanks := {}) -> Dictionary:
	return {"speaker": "tally", "event": event, "facts": {}, "blanks": blanks}


func _check(ok: bool, what: String) -> void:
	if not ok:
		_failed += 1
		printerr("FAILED: " + what)
