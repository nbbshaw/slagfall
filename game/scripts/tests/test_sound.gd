extends "screen_test.gd"
## That the screen passes events, snapshots and new runs on to the sounds and music.


func test_sound_follows_the_run() -> void:
	var sound: GameSound = screen.get_node("GameSound")
	var sim := FakeSim.new()
	_sim.make_sim = func() -> Object: return sim
	_check(sound.mood == "menu" and not sound._music.playing, "the menu's music plays before the first run")
	_sim.start(1)
	_sim.set_paused(true)
	_check(sound._music.playing, "the music starts with the run")
	_sim.event_received.emit({"type": "order_refused", "step": 1, "reason": "no_such_crew"})
	_check(sound._flat_voices.any(func(voice: AudioStreamPlayer) -> bool: return voice.playing), "an event is heard")
	sim.state.phase = "salvage"
	_sim.advanced.emit(sim.steps)
	_check(sound.mood == "salvage" and sound.layer_target("salvage") > 0.0, "the music follows the phase")
	sim.state.phase = "calm"
	_sim.start(1)
	_check(not sound._flat_voices.any(func(voice: AudioStreamPlayer) -> bool: return voice.playing), "a new run starts quiet")
	_check(sound.mood == "calm", "a new run starts with calm music")


func test_places_follow_the_run() -> void:
	var places: PlaceSound = screen.get_node("PlaceSound")
	var sim := _new_paused_run()
	var crew: Dictionary = sim.state.crews[0]
	crew.task = "gather"
	crew.target_x = crew.x
	crew.target_y = crew.y
	_sim.advanced.emit(sim.steps)
	var site := "work_gather %d" % crew.id
	_check(places.target("pad_hum") > 0.0, "the pad hums")
	_check(places.target(site) == 0.0, "work is silent while paused")
	_sim.set_paused(false)
	_check(places.target(site) == 1.0, "work is heard once the run goes on")
	_sim.set_paused(true)
	_check(places.target(site) == 0.0, "pausing silences work")
