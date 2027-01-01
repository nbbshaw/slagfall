extends "screen_test.gd"
## Saving a run by itself, and going on with it.


func test_switched_off() -> void:
	_new_paused_run().steps = 345
	_sim.save()
	SimLink.saves_runs = false
	await _reopen(false)
	_check(not _control("Continue").visible, "nothing is offered while saving is off")
	await _tap(_centre("Start"))
	_check(_sim.is_running() and _sim.step() < 100, "Start starts at once while saving is off")
	_check(_saved_step() == 345, "a new run leaves the file alone while saving is off")
	_sim._report([{"type": "run_ended", "step": 4, "outcome": "pad_lost", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13}])
	_check(_saved_step() == 345, "the end of a run leaves the file alone while saving is off")
	await _reopen(false)
	_check(_saved_step() == 345, "closing the game leaves the file alone while saving is off")
	FakeSim.saved.clear()
	_sim.start(1)
	_sim.save()
	_check(FakeSim.saved.is_empty(), "nothing is saved while saving is off")
	SimLink.saves_runs = true


func test_when_it_saves() -> void:
	var sim := _new_paused_run()
	_sim.set_process(false)
	FakeSim.saved.clear()
	_sim.set_paused(false)
	_sim._process(SimLink.SAVE_EVERY - 1.0)
	_check(FakeSim.saved.is_empty(), "it does not save all the time")
	_sim._process(1.0)
	_check(_saved_step() == sim.steps, "it saves every few seconds of play")
	_sim._report([{"type": "phase_started", "step": 0, "phase": "warning", "fall": 1, "ends_at_step": 200}])
	_sim._process(0.1)
	_check(_saved_step() == sim.steps, "it saves when a phase starts")
	_sim._process(0.1)
	_check(_saved_step() < sim.steps, "a phase is saved once")
	_sim.notification(Node.NOTIFICATION_APPLICATION_PAUSED)
	_check(_saved_step() == sim.steps, "it saves when the player leaves the game")
	_sim.set_paused(true)
	sim.steps += 1
	_sim._process(SimLink.SAVE_EVERY)
	_check(_saved_step() < sim.steps, "it does not save again and again during a pause")
	_sim._report([{"type": "run_ended", "step": 4, "outcome": "pad_lost", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13}])
	_check(FakeSim.saved.is_empty(), "the end of a run removes its save")
	_sim.save()
	_check(FakeSim.saved.is_empty(), "a run that is over is not saved again")
	_sim.start(5)
	_check(FakeSim.saved[SAVE_PATH].seed == 5, "a new run is saved at once")
	_sim._sim.problem = "in use"
	_sim._report([{"type": "run_ended", "step": 4, "outcome": "pad_lost", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13}])
	_check(not FakeSim.saved.is_empty(), "the file could not be removed")
	_sim._sim.problem = ""
	_sim.notification(Node.NOTIFICATION_APPLICATION_PAUSED)
	_check(FakeSim.saved.is_empty(), "removing it is tried again")
	_sim.set_process(true)


func test_continue() -> void:
	var old := _new_paused_run()
	old.run_seed = 77
	old.steps = 345
	old.state.fall = 3
	# Closing the game saves it.
	await _reopen()
	_check(not _sim.is_running() and _control("Continue").visible, "a saved run is offered")
	_check("Continue" in _text("Status"), "the first line of the screen names both choices")
	await _tap(_centre("Continue"))
	_check(_sim.step() == 345 and _sim.paused, "it goes on from the same step, paused")
	_check("Resume" in _text("Notice"), "the player is told how to go on")
	_check(_text("Seed") == "77", "playing again would use the same seed")
	_check(not _control("Continue").visible, "it is offered once")
	_check('"continued":true' in play_log.text() and '"step":345' in play_log.text(), "the play log says so")
	_sim.event_received.emit({"type": "run_ended", "step": 4, "outcome": "survived", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13})
	_check("after you continued" in _text("ReportText"), "the last report says what it leaves out")


func test_craters_after_continue() -> void:
	var old := _new_paused_run()
	old.run_seed = 77
	old.steps = 345
	for landing: Array in [[300, 4000, 2], [340, 9000, 4]]:
		_sim._report([{"type": "slag_landed", "step": landing[0], "zone": 1, "pile": 9, "x": landing[1], "y": 5000, "size": landing[2]}])
	_sim.save()
	# After the last save, as before a crash.
	old.problem = "disk full"
	_sim._report([{"type": "slag_landed", "step": 360, "zone": 1, "pile": 9, "x": 100, "y": 100, "size": 1}])
	await _reopen()
	await _tap(_centre("Continue"))
	_check(_sim.craters.craters == [{"x": 4000, "y": 5000, "size": 2, "step": 300}, {"x": 9000, "y": 5000, "size": 4, "step": 340}],
			"it knows where slag landed: %s" % [_sim.craters.craters])
	_check(_craters_drawn() == 2, "and draws those craters: %d" % _craters_drawn())
	_sim.start(77)
	_check(_sim.craters.craters.is_empty(), "a new run on the same map has none")
	_sim.craters.restore(SAVE_PATH, "77", 999)
	_check(_sim.craters.craters.is_empty(), "nor does its file")
	for text: String in ["", "{", "[]", '{"seed":"77","craters":[3,{"x":"a"},{"x":1,"y":1,"size":900,"step":1}]}']:
		var file := FileAccess.open(SAVE_PATH + CraterLog.ENDING, FileAccess.WRITE)
		file.store_string(text)
		file.close()
		_sim.craters.restore(SAVE_PATH, "77", 999)
		_check(_sim.craters.craters.is_empty(), "a damaged file brings none: " + text)


func _craters_drawn() -> int:
	if view._light != null:
		return view._light._light._pits.size()
	return view._slag._crater_count if view._slag != null else view._craters.get_child_count()


func test_opened_to_continue() -> void:
	var old := _new_paused_run()
	old.steps = 345
	_sim.save()
	await _reopen()
	screen.open_with({})
	_check(not _sim.is_running(), "nothing goes on by itself")
	screen.open_with({"continue": true})
	_check(_sim.step() == 345 and _sim.paused, "another screen can ask to continue")


func test_continue_and_the_first_order() -> void:
	var old := _new_paused_run()
	old.steps = 345
	_sim.save()
	await _reopen()
	await _tap(_centre("Continue"))
	_check(not _sim.waits_for_order and _text("Pause") == "Resume", "a run that has begun does not wait for a first order")
	_sim.send({"type": "move_crew", "crew": 1, "x": 0, "y": 0})
	_check(_sim.paused, "so an order does not end the pause")
	_sim.start(1)
	await _reopen()
	await _tap(_centre("Continue"))
	_check(_sim.waits_for_order and _text("Pause") == "Begin", "a run saved before its first order still waits")
	_check("Give an order" in _text("Notice") and "Give an order" in _text("Status"), "and says how it begins")
	_sim.send({"type": "move_crew", "crew": 1, "x": 0, "y": 0})
	_check(not _sim.paused, "the first order starts it")
	_sim.set_paused(true)


func test_start_warns() -> void:
	_new_paused_run()
	_sim.save()
	await _reopen()
	await _tap(_centre("Start"))
	_check(not _sim.is_running() and "replace" in _text("Notice"), "Start warns before it replaces a saved run")
	_check(_text("Start") == "Replace?", "the button says what pressing it again does")
	hud.pace.open_more(false)
	hud.pace.open_more(true)
	await tree.process_frame
	_check(_text("Start") == "Start", "closing More takes the question back")
	await _tap(_centre("Start"))
	_check(not _sim.is_running(), "it asks again")
	hud.setup._asked_at -= SetupPanel.TOO_SOON
	await _tap(_centre("Start"))
	_check(_sim.is_running() and _sim.step() < 100, "pressing it again starts a new run")
	_check('"continued":false' in play_log.text(), "the play log knows it is new")
	_sim.set_paused(true)


func test_save_that_cannot_open() -> void:
	for reason: String in ["other_version", "damaged"]:
		await _reopen(true, reason)
		_check(not _control("Continue").visible, "a save that is %s is not offered" % reason)
		_check(tr("screen.save." + reason) == _text("Status"), "the player is told why, for as long as it takes")
		_check(FakeSim.saved.get(SAVE_PATH) == reason, "the file stays")
	await _tap(_centre("Start"))
	_check(_sim.is_running(), "a new run starts at once")


func test_save_fails() -> void:
	var sim := _new_paused_run()
	sim.problem = "disk full"
	hud.notice.hide()
	_sim.save()
	_check(_control("NoticePanel").visible and "could not be saved" in _text("Notice"), "the player is told")
	hud.notice.hide()
	_sim.save()
	_check(not _control("NoticePanel").visible, "but only once")
	_new_paused_run().problem = "disk full"
	_sim.save()
	_check("could not be saved" in _text("Notice"), "and again in the next run")


func test_a_new_run_forgets_who_waits() -> void:
	var waits := {"type": "crew_awaits_treatment", "step": 1, "crew": 1, "x": 0, "y": 0, "rare_metal_cost": 5}
	_new_paused_run()
	_sim.event_received.emit(waits)
	var alone := _text("Notice")
	_new_paused_run()
	_sim.event_received.emit(waits)
	_check(_text("Notice") == alone, "crews of an earlier run are not named")


func test_partial_report() -> void:
	var report := FallReport.new()
	report.continue_run(2, "fall")
	_check("no losses" not in report.title() and "after you continued" in report.text(),
			"a fall that was seen in part does not claim there were no losses")
	report.start_fall(3)
	_check("after you continued" not in report.text(), "the next fall is whole")
	_check("after you continued" in report.run_text(), "the run is not")
	report.continue_run(1, "calm")
	_check("after you continued" not in report.run_text(), "nothing is missing before the first fall")


func _saved_step() -> int:
	return FakeSim.saved[SAVE_PATH].steps


## Closes the game and opens it again. `file` takes the place of what closing it saved.
func _reopen(saving := true, file := "") -> void:
	_main.queue_free()
	await tree.process_frame
	# What is there once the game has closed. Opening a test's game starts from nothing.
	var saved := FakeSim.saved.duplicate()
	var craters := FileAccess.get_file_as_string(SAVE_PATH + CraterLog.ENDING)
	await open_game()
	SimLink.saves_runs = saving
	FakeSim.saved = saved
	if not craters.is_empty():
		FileAccess.open(SAVE_PATH + CraterLog.ENDING, FileAccess.WRITE).store_string(craters)
	if not file.is_empty():
		FakeSim.saved[SAVE_PATH] = file
	_sim.make_sim = func() -> Object: return FakeSim.new()
	screen.look_for_save()
	await tree.process_frame
