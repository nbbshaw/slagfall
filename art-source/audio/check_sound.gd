extends SceneTree
## Checks that every event in crates/sim/FORMATS.md has a sound, and that the music follows
## the danger. Import the project first.
## Run: godot --headless --path game --script ../art-source/audio/check_sound.gd

var _failed := 0
var _errors := ErrorCounter.new()


## Counts script errors, because one stops a check early without any other sign.
class ErrorCounter:
	extends Logger
	var count := 0
	func _log_error(_function: String, _file: String, _line: int, _code: String, _rationale: String,
			_editor_notify: bool, error_type: int, _backtraces: Array[ScriptBacktrace]) -> void:
		if error_type == ERROR_TYPE_SCRIPT:
			count += 1


func _initialize() -> void:
	OS.add_logger(_errors)
	await process_frame
	var sound := GameSound.new()
	root.add_child(sound)
	await process_frame
	sound.clear()
	_check_events(sound)
	_check_saves(sound)
	_check_every_file_is_used(sound)
	_check_music(sound)
	await _check_themes(sound)
	_check_refusal_keeps_the_horn(sound)
	await _check_voices(sound)
	sound.queue_free()
	# The audio thread needs a moment to let go of what was playing.
	await create_timer(0.3).timeout
	_check(_errors.count == 0, "no script errors, not %d" % _errors.count)
	print("Failed checks: %d" % _failed)
	quit(1 if _failed else 0)


func _check(passed: bool, what: String) -> void:
	if not passed:
		_failed += 1
		printerr("Failed: " + what)


## The examples in FORMATS.md are kept true by a test of the simulation.
func _example_events() -> Array[Dictionary]:
	var path := ProjectSettings.globalize_path("res://").path_join("../crates/sim/FORMATS.md")
	var text := FileAccess.get_file_as_string(path)
	var section := text.get_slice("## Events out", 1).get_slice("\n## ", 0)
	var events: Array[Dictionary] = []
	for line in section.split("\n"):
		if line.begins_with("{"):
			events.append(JSON.parse_string(line))
	return events


func _check_events(sound: GameSound) -> void:
	var events := _example_events()
	_check(events.size() > 20, "the examples were found")
	for event in events:
		var chosen := GameSound.sound_for(event)
		if event.type in GameSound.SILENT:
			_check(chosen.is_empty(), "%s is silent" % event.type)
		else:
			_check(sound.has_sound(chosen), "%s has a sound, not '%s'" % [event.type, chosen])
	for phase in GameSound.PHASES:
		_check(sound.has_sound(phase + "_started"), "the %s phase has a sound" % phase)


func _check_saves(sound: GameSound) -> void:
	var saved := {"step": 9, "type": "crew_saved", "crew": 1, "reason": "shield", "shield": 1, "zone": 3, "x": 1, "y": 1, "size": 2}
	_check(sound.play_event(saved) == "shield_saved", "a crew saved by a shield is heard")
	_check(sound.play_event(saved.merged({"crew": 2}, true)).is_empty(), "a second crew saved from the same slag is not")
	_check(sound.play_event(saved.merged({"crew": 3, "reason": "shelter"}, true)) == "crew_saved_shelter", "shelter sounds different")
	_check(sound.play_event(saved.merged({"zone": 4}, true)) == "shield_saved", "the next piece of slag is heard")


func _check_every_file_is_used(sound: GameSound) -> void:
	var used: Array[String] = []
	for event in _example_events():
		for change: Dictionary in [{}, {"size": 1}, {"size": 2}, {"size": 3}, {"heat": 0}, {"heat": 1}, {"health": 0},
				{"health": 1}, {"task": "shelter"}, {"reason": "shield"}, {"reason": "shelter"}, {"rare_metal": 1}, {"rare_metal": 0},
				{"phase": "calm"}, {"phase": "fall"}, {"phase": "salvage"}, {"outcome": "pad_lost"}]:
			used.append(GameSound.sound_for(event.merged(change, true)))
	for name: String in sound._sounds:
		_check(name in used, "%s is used" % name)


func _check_music(sound: GameSound) -> void:
	_check(sound._music.playing, "clear starts the music")
	GameSound._limit_master()
	_check(AudioServer.get_bus_effect_count(0) == 1, "Master has one limiter, however often a GameSound is made")
	var snapshot := {"step": 100, "phase": "warning", "phase_ends_at_step": 550, "outcome": null, "pad": {"health": 100, "max_health": 100}}
	sound.play_event({"step": 100, "type": "phase_started", "phase": "warning", "fall": 1, "ends_at_step": 550})
	sound.follow(snapshot)
	var early := sound.layer_target("pulse")
	sound.follow(snapshot.merged({"step": 540}, true))
	_check(sound.layer_target("pulse") > early, "the pulse grows through the warning")
	_check(sound.layer_target("fall") == 0.0, "no drums before the fall")
	sound.follow(snapshot.merged({"phase": "fall"}, true))
	_check(sound.layer_target("fall") == 1.0, "drums during the fall")
	sound.follow(snapshot.merged({"phase": "calm"}, true))
	_check(sound.layer_target("pulse") == 0.0, "a healthy calm is calm")
	sound.follow(snapshot.merged({"phase": "calm", "pad": {"health": 30, "max_health": 100}}, true))
	_check(sound.layer_target("pulse") > 0.0, "a calm with a weak pad is not")
	sound.follow(snapshot.merged({"outcome": "pad_lost"}, true))
	_check(sound.layer_target("calm") == 0.0, "the music stops when the pad is lost")


## The themes and the layers of a run take turns, and an ending plays once.
func _check_themes(sound: GameSound) -> void:
	var themes := sound._themes
	var snapshot := {"step": 9, "phase": "salvage", "phase_ends_at_step": 9, "outcome": null, "pad": {"health": 100, "max_health": 100}}
	_check(themes._players.menu.stream.loop, "the menu music loops")
	sound.play_menu()
	_check(themes._players.menu.playing, "the menu has music")
	for layer in GameSound.LAYERS:
		_check(sound.layer_target(layer) == 0.0, "the %s layer is silent in the menu" % layer)
	sound.clear()
	_check(themes.current().is_empty() and sound.layer_target("calm") == 1.0, "a new run swaps the menu music for the calm")
	for outcome: String in ThemeMusic.ENDINGS:
		var theme := ThemeMusic.ENDINGS[outcome]
		sound.clear()
		sound.play_event({"step": 9, "type": "run_ended", "outcome": outcome, "fall": 5, "rare_metal": 0, "rare_metal_gathered": 0})
		for time in 2:
			sound.follow(snapshot.merged({"outcome": outcome}, true))
		_check(themes.current() == theme and themes._players[theme].playing, "%s plays the %s music" % [outcome, theme])
		_check(not themes._players[theme].stream.loop, "the %s music plays once" % theme)
		_check(sound.layer_target("calm") == 0.0, "the calm layer makes way for the %s music" % theme)
	sound.clear()
	await create_timer(GameSound.FADE_SECONDS + 0.5).timeout
	for theme in themes._players:
		_check(not themes._players[theme].playing, "the %s music has faded out" % theme)


func _check_refusal_keeps_the_horn(sound: GameSound) -> void:
	sound.clear()
	sound._last_played.clear()
	sound.play_event({"step": 1, "type": "phase_started", "phase": "warning", "fall": 1, "ends_at_step": 9})
	sound.play_event({"step": 1, "type": "order_refused", "reason": "crew_down"})
	var playing := sound._flat_voices.filter(func(flat: AudioStreamPlayer) -> bool: return flat.playing)
	_check(playing.size() == 2, "a refused order does not cut off the warning horn")


## Fills every voice with small sounds, then checks that slag is still heard.
func _check_voices(sound: GameSound) -> void:
	for number in GameSound.VOICES + 5:
		sound._last_played.clear()
		sound.play_event({"step": number, "type": "crew_ordered", "crew": 1, "x": 0, "y": 0})
	sound.play_event({"step": 1, "type": "slag_landed", "zone": 1, "pile": 1, "x": 0, "y": 0, "size": 3})
	await process_frame
	var heard := sound._voices.any(func(voice: AudioStreamPlayer3D) -> bool:
		return voice.playing and voice.stream == sound._sounds["slag_landed_large"])
	_check(heard, "slag is heard over a crowd of small sounds")
