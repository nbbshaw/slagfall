extends "screen_test.gd"
## Starting, pausing and speed, and how time turns into steps.


func test_without_simulation() -> void:
	_sim.make_sim = func() -> Object: return null
	await _tap(_centre("Pause"))
	_check("Press Start" in _text("Notice"), "Pause says why it did nothing")
	await _tap(_centre("Start"))
	_check(not _sim.is_running(), "nothing runs without the library")
	_check("not built" in _text("Notice"), "the player is told why Start did nothing")


func test_run_controls() -> void:
	_sim.make_sim = func() -> Object: return FakeSim.new()
	await _tap(_centre("Start"))
	_check(_sim.is_running() and not _sim.paused, "touching Start starts a run")
	_camera.look_at_ground(Vector3.ZERO)
	_sim.start(1)
	_check(_camera.ground_at(Vector2(640, 360)).distance_to(Vector3(128, 0, 128)) < 0.1, "a new run looks at the pad")
	_check(not _control("Notice").visible, "starting takes away the last notice")
	await _tap(_centre("Pause"))
	_check(_sim.paused, "touching Pause pauses once")
	_check(_text("Pause") == "Resume", "Pause turns into Resume")
	var before := _sim.step()
	_sim._process(0.2)
	_check(_sim.step() == before, "a paused run does not advance")
	await _click(_centre("Pause"))
	_check(not _sim.paused, "clicking Resume resumes")
	await _click(_centre("Speed4"))
	_check(_sim.speed == 4, "clicking 4x sets the speed")
	await _press_key(KEY_SPACE)
	_check(_sim.paused, "Space pauses")
	await _press_key(KEY_2)
	_check(_sim.speed == 2, "the 2 key sets 2x")
	await _tap(_centre("More"))
	await tree.process_frame
	await _tap(_centre("Check"))
	_check("recording" in _text("Status"), "the device check shows its checksum")


func test_steps_follow_time() -> void:
	var events: Array[Dictionary] = []
	var listen := func(event: Dictionary) -> void: events.append(event)
	_sim.set_process(false)
	_sim.start(7)
	_sim.set_speed(1)
	_sim.event_received.connect(listen)
	for frame in 32:
		_sim._process(1.0 / 32.0)
	_check(_sim.step() == 20, "one second at 1x is 20 steps, not %d" % _sim.step())
	_check(events.size() > 0, "events reach the interface")
	_sim.set_speed(4)
	for frame in 32:
		_sim._process(1.0 / 32.0)
	_check(_sim.step() == 100, "one second at 4x is 80 more steps")
	_sim._process(60.0)
	_check(_sim.step() == 120, "a long stall does not fast-forward the run")
	events.clear()
	_sim.set_paused(true)
	_sim.send({"type": "move_crew", "crew": 2, "x": 0, "y": 0})
	_check(events.size() == 1 and events[0].step == 120, "an order is answered at once, even while paused")
	_sim.event_received.disconnect(listen)
	_sim.set_paused(true)
	_sim.set_process(true)


func test_seed_box() -> void:
	await _tap(_centre("More"))
	await tree.process_frame
	await _tap(_centre("Seed"))
	_check(_control("Seed").has_focus(), "touching the seed box selects it")
	await _tap(Vector2(640, 300))
	_check(not _control("Seed").has_focus(), "touching the map leaves the seed box")


func test_notice_waits() -> void:
	_new_paused_run()
	var timer: Timer = hud.status.get_node("NoticeTimer")
	hud.status.show_notice("Wait for me.")
	timer.start(0.05)
	await tree.create_timer(0.2).timeout
	_check(_control("Notice").visible, "a message waits while the game is paused")
	_sim.set_paused(false)
	await tree.create_timer(0.2).timeout
	_check(not _control("Notice").visible, "it goes once the game goes on")
	_sim.set_paused(true)
	_sim.event_received.emit({"type": "run_ended", "step": 4, "outcome": "pad_lost", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13})
	hud.status.show_notice("The run is over.")
	timer.start(0.05)
	await tree.create_timer(0.2).timeout
	_check(not _control("Notice").visible, "a message goes once the run is over")
