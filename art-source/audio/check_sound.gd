extends SceneTree
## Checks that every event in crates/sim/FORMATS.md has a sound, and that the music follows
## the danger. Import the project first.
## Run: godot --headless --path game --script ../art-source/audio/check_sound.gd

var _failed := 0


func _initialize() -> void:
	await process_frame
	var sound := GameSound.new()
	root.add_child(sound)
	await process_frame
	sound.clear()
	_check_events(sound)
	_check_saves(sound)
	_check_gaps(sound)
	_check_weakened_waves(sound)
	_check_crews_in_zones(sound)
	_check_loads(sound)
	_check_cue(sound)
	_check_every_file_is_used(sound)
	await _check_music(sound)
	await _check_themes(sound)
	_check_refusal_keeps_the_horn(sound)
	await _check_voices(sound)
	sound.queue_free()
	# The audio thread needs a moment to let go of what was playing.
	await create_timer(0.3).timeout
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
	var hurt := {"step": 9, "type": "hive_hurt_crew", "crew": 1, "x": 1, "y": 1, "damage": 2, "health": 0}
	_check(GameSound.sound_for(hurt) == "crew_down", "a crew that the hive puts down is heard")


## The click before a line of talk never joins a sound that matters, and silences none.
func _check_cue(sound: GameSound) -> void:
	sound.clear()
	_check(sound.play_cue("tally", 0), "Tally's click is heard")
	_check(is_equal_approx(sound._cue.pitch_scale, GameSound.TALLY_PITCH), "at a pitch of its own")
	_check(sound._last_played.is_empty(), "and keeps no other sound away")
	_check(not sound.play_cue("crew", 2), "the next line does not click at once")
	for heard: String in ["pad_damaged", "crew_ordered"]:
		sound.clear()
		sound._last_played[heard] = Time.get_ticks_msec()
		_check(not sound.play_cue("crew", 2), "no click just after " + heard)
		sound._last_played[heard] -= GameSound.CUE_AFTER
		_check(sound.play_cue("crew", 2), "but a second later")
	sound.clear()


## Forty enemies hit the pad once a second each, a step apart.
func _check_gaps(sound: GameSound) -> void:
	_check(not sound._too_soon("enemy_hit_pad"), "the first blow is heard")
	sound._last_played["enemy_hit_pad"] -= GameSound.SHORTEST_GAP
	_check(sound._too_soon("enemy_hit_pad"), "one a step later is not")
	sound._last_played["enemy_hit_pad"] -= GameSound.LONGER_GAPS.enemy_hit_pad
	_check(not sound._too_soon("enemy_hit_pad"), "one a moment later is")


## The new forecast of each wave comes in the same step, just before.
func _check_weakened_waves(sound: GameSound) -> void:
	var forecast := func(voice: AudioStreamPlayer3D) -> bool:
		return voice.playing and voice.stream == sound._sounds["wave_forecast"]
	sound.play_event({"step": 97, "type": "wave_forecast", "fall": 3, "last_stand": false, "x": 1, "y": 1})
	_check(sound._voices.any(forecast), "a forecast is heard")
	sound.play_event({"step": 97, "type": "waves_weakened"})
	_check(not sound._voices.any(forecast), "waves that weaken are heard instead of their new forecast")
	var next := {"step": 200, "type": "wave_forecast", "fall": 3, "last_stand": true, "x": 1, "y": 1}
	var dips := [0]
	var count := func() -> void: dips[0] += 1
	sound.important_heard.connect(count)
	_check(sound.play_event({"step": 200, "type": "wave_started", "fall": 2, "x": 1, "y": 1}) == "wave_started", "a wave that sets off is heard")
	_check(dips[0] == 1, "and the music dips under it, as under the horn")
	sound.important_heard.disconnect(count)
	_check(sound.play_event(next).is_empty(), "the forecast of the next wave does not play over it")


## The bell that sends a crew away is the same in fog and under slag, and rings once for several crews.
func _check_crews_in_zones(sound: GameSound) -> void:
	var bells := func() -> int:
		return sound._voices.filter(func(voice: AudioStreamPlayer3D) -> bool:
			return voice.playing and voice.stream == sound._sounds["fog_endangers_crew"]).size()
	sound.clear()
	for crew in [1, 2]:
		sound.play_event({"step": 261, "type": "crew_in_zone", "crew": crew, "zone": 3, "x": 1, "y": 1, "lands_at_step": 361})
	_check(bells.call() == 1, "two crews in a landing zone are one bell")
	_check("fog_endangers_crew" in GameSound.IMPORTANT, "which is heard across the whole map")
	_check(sound.play_event({"step": 261, "type": "zone_exact", "zone": 3, "x": 1, "y": 1, "likely_size": 2, "lands_at_step": 361}).is_empty(), "a zone without a crew is silent")
	sound.clear()


## Metal that must be carried is heard once, when it counts.
func _check_loads(sound: GameSound) -> void:
	var gathered := {"step": 340, "type": "metal_gathered", "crew": 2, "pile": 8, "x": 1, "y": 1, "metal": 1, "rare_metal": 0}
	var delivered := {"step": 1081, "type": "load_delivered", "crew": 2, "x": 1, "y": 1, "metal": 20, "rare_metal": 0, "back_to_pile": 2}
	sound.follow({"phase": "calm", "outcome": null, "crews": [{"id": 2}]})
	_check(sound.play_event(gathered) == "metal_gathered", "metal that counts at once is heard at the pile")
	sound.follow({"phase": "calm", "outcome": null, "crews": [{"id": 2, "load": {}}]})
	_check(sound.play_event(gathered).is_empty(), "metal that must be carried is not")
	_check(sound.play_event(delivered) == "metal_gathered", "it is heard at home")
	_check(sound.play_event(delivered.merged({"rare_metal": 3}, true)) == "rare_metal_gathered", "and so is rare metal")
	sound.clear()
	_check(sound.play_event(gathered) == "metal_gathered", "a new run forgets the carrying")


func _check_every_file_is_used(sound: GameSound) -> void:
	var used: Array[String] = []
	for event in _example_events():
		for change: Dictionary in [{}, {"size": 1}, {"size": 2}, {"size": 3}, {"heat": 0}, {"heat": 1}, {"health": 0},
				{"health": 1}, {"task": "shelter"}, {"reason": "shield"}, {"reason": "shelter"}, {"rare_metal": 1}, {"rare_metal": 0},
				{"phase": "calm"}, {"phase": "fall"}, {"phase": "salvage"}, {"outcome": "pad_lost"}, {"loaded": true}, {"loaded": false}]:
			used.append(GameSound.sound_for(event.merged(change, true)))
	for name: String in sound._sounds:
		_check(name in used, "%s is used" % name)


func _check_music(sound: GameSound) -> void:
	var music := sound._music
	_check(music.playing and music.kind == "calm", "clear starts the calm music")
	GameSound._limit_master()
	_check(AudioServer.get_bus_effect_count(0) == 1, "Master has one limiter, however often a GameSound is made")
	var calms := music._calms.size()
	_check(calms > 0, "the calm tracks are found")
	for run in 5:
		sound.clear()
		var heard: Array[String] = [music.track]
		for fall in range(1, calms):
			var stopped_at := 30.0
			music._now.seek(stopped_at)
			_pass_a_fall(sound, fall)
			_check(music.track == heard[-1], "the next calm goes on with the same track")
			_check(absf(music._now.get_playback_position() - stopped_at) < 1.0, "it goes on where it stopped")
			music._now.seek(music._now.stream.get_length() - RunMusic.WORTH_RESUMING / 2)
			_pass_a_fall(sound, fall)
			_check(music.track not in heard, "no calm track comes back before all are heard")
			_check(music._now.get_playback_position() < 1.0, "a new calm track starts at its beginning")
			heard.append(music.track)
			var track := music.track
			sound.follow({"phase": "calm", "outcome": null})
			_check(music.track == track, "a snapshot of the same calm changes nothing")
	for fall in 30:
		var last := music.track
		music._now.seek(music._now.stream.get_length() - RunMusic.WORTH_RESUMING / 2)
		_pass_a_fall(sound, fall)
		_check(calms == 1 or music.track != last, "a calm track that ends is not the next one again")
	var warned := [0]
	sound.important_heard.connect(func() -> void: warned[0] += 1)
	sound.play_event({"step": 2, "type": "slag_landed", "zone": 1, "pile": 1, "x": 0, "y": 0, "size": 3})
	_check(warned[0] == 0, "slag does not dip the music")
	await create_timer(RunMusic.FADE_SECONDS.calm + 0.2).timeout
	_check(music.get_child_count() == 1 and is_equal_approx(music._now.volume_linear, 1.0), "one track is left after many changes")
	var heard_now := sound.find_children("*", "AudioStreamPlayer", true, false).filter(
		func(player: AudioStreamPlayer) -> bool: return player.playing and player.bus == GameSound.MUSIC_BUS)
	_check(heard_now.size() == 1, "one player makes all of the music")
	if calms > 1:
		var ending := music.track
		music._now.seek(music._now.stream.get_length() - 2.0)
		await create_timer(0.5).timeout
		_check(music.kind == "calm" and music.track != ending, "a long calm goes on to another track before the first ends")
		await create_timer(RunMusic.FADE_SECONDS.calm + 0.2).timeout
		_check(music.get_child_count() == 1, "one track is left in a long calm")
	var old: WeakRef = weakref(music._now.stream)
	sound._last_played.clear()
	sound.play_event({"step": 2, "type": "phase_started", "phase": "warning", "fall": 1, "ends_at_step": 9})
	await create_timer(0.5).timeout
	_check(warned[0] == 1 and music._dip == RunMusic.DIPPED, "the music dips under the warning horn")
	_check(music._leaving.size() == 1, "the calm fades out under the warning")
	await create_timer(RunMusic.DIP_SECONDS + RunMusic.DIP_UP).timeout
	_check(music._dip == 1.0 and is_equal_approx(music._now.volume_linear, 1.0), "the music comes back after the horn")
	_check(music.get_child_count() == 1 and old.get_ref() == null, "the old track leaves the memory after the fade")


## Goes from one calm through the danger to the next.
func _pass_a_fall(sound: GameSound, fall: int) -> void:
	for phase: String in ["warning", "fall", "salvage"]:
		sound.play_event({"step": 1, "type": "phase_started", "phase": phase, "fall": fall, "ends_at_step": 9})
		_check(sound._music.track == phase, "the %s has its own music" % phase)
	sound.play_event({"step": 1, "type": "phase_started", "phase": "calm", "fall": fall + 1, "ends_at_step": 9})
	_check(sound._music.kind == "calm", "the calm music comes back after the salvage")


## The themes and the music of a run take turns, and an ending plays once.
func _check_themes(sound: GameSound) -> void:
	var themes := sound._themes
	var snapshot := {"step": 9, "phase": "salvage", "phase_ends_at_step": 9, "outcome": null, "pad": {"health": 100, "max_health": 100}}
	_check(themes._players.menu.stream.loop, "the menu music loops")
	sound.play_menu()
	_check(themes._players.menu.playing, "the menu has music")
	_check(not sound._music.playing, "the music of a run is silent in the menu")
	sound.clear()
	_check(themes.current().is_empty() and sound._music.playing, "a new run swaps the menu music for the calm")
	_check(GameSound.sound_for({"type": "run_ended", "outcome": "not_secured"}) != "run_survived", "a region that was not taken does not sound like a win")
	for outcome: String in ThemeMusic.ENDINGS:
		var theme := ThemeMusic.ENDINGS[outcome]
		sound.clear()
		sound.play_event({"step": 9, "type": "run_ended", "outcome": outcome, "fall": 5, "rare_metal": 0, "rare_metal_gathered": 0})
		for time in 2:
			sound.follow(snapshot.merged({"outcome": outcome}, true))
		_check(themes.current() == theme and themes._players[theme].playing, "%s plays the %s music" % [outcome, theme])
		_check(not themes._players[theme].stream.loop, "the %s music plays once" % theme)
		_check(not sound._music.playing, "the calm makes way for the %s music" % theme)
		themes._players[theme].finished.emit()
		_check(themes.current() == "menu", "the menu music follows the %s music" % theme)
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
