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
	_check(_sim.is_running() and _sim.paused, "touching Start opens a run that has not begun")
	_camera.look_at_ground(Vector3.ZERO)
	_sim.start(1)
	_check(_camera.ground_at(Vector2(640, 360)).distance_to(Vector3(128, 0, 128)) < 0.1, "a new run looks at the pad")
	_check("Give an order" in _text("Notice") and "Give an order" in _text("Status"), "a new run says how it begins")
	_check(_text("Pause") == "Begin", "Pause is the button for it")
	await _tap(_centre("Pause"))
	_check(not _sim.paused, "touching Begin begins")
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
	await _press_key(KEY_X)
	_check(_sim.speed == 2, "the X key sets 2x")
	await _tap(_centre("More"))
	await tree.process_frame
	await _tap(_centre("Check"))
	_check("recording" in _text("Status"), "the device check shows its checksum")


func test_first_order_begins_the_run() -> void:
	_sim.make_sim = func() -> Object: return FakeSim.new()
	_sim.start(1)
	_sim.set_speed(4)
	_sim.start(1)
	_check(_sim.speed == 1 and _pressed("Speed1"), "every run begins at normal speed")
	var sim: FakeSim = _sim._sim
	orders.toggle_crew(1)
	_sim._process(1.0)
	_check(_sim.paused and _sim.step() == 0, "choosing a crew does not start the clock")
	sim.refusal = "outside_map"
	_sim.send({"type": "move_crew", "crew": 1, "x": 0, "y": 0})
	_check(_sim.paused, "nor does an order that is refused")
	_main.open_settings()
	await tree.process_frame
	await _press_key(KEY_ESCAPE)
	await tree.process_frame
	_check(_sim.paused and _sim.waits_for_order, "nor does a look at the settings")
	sim.refusal = ""
	_sim.send({"type": "move_crew", "crew": 1, "x": 0, "y": 0})
	_check(not _sim.paused, "the first accepted order starts it")
	_sim.set_paused(true)
	_check(_text("Pause") == "Resume", "a later pause is an ordinary one")
	_sim.send({"type": "move_crew", "crew": 1, "x": 0, "y": 0})
	_check(_sim.paused, "and orders do not end it")


## A second press at the same place must reach the same button, on any screen.
func test_restart_stays_in_place() -> void:
	_new_paused_run()
	(_control("More") as Button).button_pressed = true
	for width: int in range(360, 1000, 40):
		tree.root.size = Vector2i(width, 720)
		for frame in 3:
			await tree.process_frame
		var place := _control("Start").get_global_rect()
		hud.setup.press_start_button()
		for frame in 3:
			await tree.process_frame
		_check("End" in _text("Start"), "Restart asks")
		_check(_control("Start").get_global_rect() == place, "Restart stays in place %d wide" % width)
		_check("lost" in _text("Notice") and _control("NoticePanel").visible, "it says what is at stake")
		hud.setup._stop_asking()
		_check(not _control("NoticePanel").visible, "the message goes with the question")
	(_control("More") as Button).button_pressed = false
	tree.root.size = Vector2i(1280, 720)


## The numbers of the frame meter change twice a second. No button may move with them.
func test_frame_meter_moves_nothing() -> void:
	_new_paused_run()
	(_control("More") as Button).button_pressed = true
	var meter := _control("FrameMeter") as FrameMeter
	meter.set_process(false)
	for width: int in range(360, 1000, 40):
		tree.root.size = Vector2i(width, 720)
		var places: Array[Rect2] = []
		for numbers: Vector2i in [Vector2i(1, 1), Vector2i(60, 17), Vector2i(144, 1500)]:
			meter.text = meter.words(numbers.x, numbers.y)
			for frame in 4:
				await tree.process_frame
			places.append(_control("Start").get_global_rect())
		_check(places[0] == places[1] and places[1] == places[2], "Start stays in place %d wide: %s" % [width, places])
	meter.set_process(true)
	(_control("More") as Button).button_pressed = false
	tree.root.size = Vector2i(1280, 720)


func test_restart_asks_first() -> void:
	_new_paused_run()
	var runs := [0]
	var count := func(_seed: int) -> void: runs[0] += 1
	_sim.started.connect(count)
	hud.pace.open_more(true)
	await tree.process_frame
	await _tap(_centre("Start"))
	await _tap(_centre("Start"))
	_check(runs[0] == 0, "a hasty double tap on Restart does not end a run")
	_check("End" in _text("Start") and "lost" in _text("Notice"), "Restart says what it will do")
	hud.pace.open_more(false)
	hud.pace.open_more(true)
	await tree.process_frame
	_check(_text("Start") == "Restart", "closing More takes the question back")
	await _tap(_centre("Start"))
	hud.setup._asked_at -= SetupPanel.TOO_SOON
	await _tap(_centre("Start"))
	_check(runs[0] == 1, "a second press starts over")
	_sim.set_paused(true)
	_sim.event_received.emit({"type": "run_ended", "step": 4, "outcome": "pad_lost", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13})
	hud.pace.open_more(true)
	await tree.process_frame
	await _tap(_centre("Start"))
	_check(runs[0] == 2, "after the end, one press is enough")
	_sim.set_paused(true)
	_sim.started.disconnect(count)


func test_steps_follow_time() -> void:
	var events: Array[Dictionary] = []
	var listen := func(event: Dictionary) -> void: events.append(event)
	_sim.set_process(false)
	_sim.start(7)
	_sim.set_paused(false)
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
	var timer: Timer = hud.notice.get_node("NoticeTimer")
	hud.notice.show_notice("Wait for me.")
	timer.start(0.05)
	await tree.create_timer(0.2).timeout
	_check(_control("NoticePanel").visible, "a message waits while the game is paused")
	_sim.set_paused(false)
	await tree.create_timer(0.2).timeout
	_check(not _control("NoticePanel").visible, "it goes once the game goes on")
	_sim.set_paused(true)
	_sim.event_received.emit({"type": "run_ended", "step": 4, "outcome": "pad_lost", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13})
	hud.notice.show_notice("The run is over.")
	timer.start(0.05)
	await tree.create_timer(0.2).timeout
	_check(not _control("NoticePanel").visible, "a message goes once the run is over")


func test_message_moves_nothing() -> void:
	var sim := _new_paused_run()
	hud.report.show_report("Fall 1: 1 loss", "The pad lost 30 health.", false)
	hud.notice.hide()
	await tree.process_frame
	await tree.process_frame
	var before := _control("ReportPanel").get_global_rect()
	orders.toggle_crew(2)
	await tree.process_frame
	await tree.process_frame
	_check(_control("NoticePanel").is_visible_in_tree(), "choosing a crew shows a hint")
	_check(_control("ReportPanel").get_global_rect() == before, "a hint does not move the report")
	sim.command = {}
	await _tap(_centre("NoticePanel"))
	_check(not sim.command.is_empty(), "a tap on a hint reaches the map")


func test_keyboard_leaves_the_seed_in_view() -> void:
	var area: SafeArea = hud.get_node("SafeArea")
	(_control("More") as Button).button_pressed = true
	await tree.process_frame
	var seed_box: LineEdit = _control("Seed")
	seed_box.grab_focus()
	var real := area.keyboard_height
	area.keyboard_height = func() -> int: return 400
	area.set_process(true)
	await tree.process_frame
	await tree.process_frame
	var scale := tree.root.content_scale_factor
	_check(seed_box.get_global_rect().end.y <= tree.root.get_visible_rect().size.y - 400 / scale,
			"the box being typed in stays above the keyboard")
	area.keyboard_height = func() -> int: return 0
	await tree.process_frame
	await tree.process_frame
	_check(is_zero_approx(area.position.y), "the screen comes back down")
	area.set_process(false)
	area.keyboard_height = real
	seed_box.release_focus()
	(_control("More") as Button).button_pressed = false
