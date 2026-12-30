extends "screen_test.gd"
## Saving a run by itself, and going on with it.


func open_game() -> void:
	SimLink.saves_runs = true
	await super()


func close_game() -> void:
	await super()
	SimLink.saves_runs = false


func test_switched_off() -> void:
	_new_paused_run()
	_sim.save()
	SimLink.saves_runs = false
	await _reopen(false)
	_check(not _control("Continue").visible, "nothing is offered while saving is off")
	await _tap(_centre("Start"))
	_check(_sim.is_running() and _sim.step() < 100, "Start starts at once while saving is off")
	FakeSim.saved.clear()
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
	_sim._report([{"type": "run_ended", "step": 4, "outcome": "pad_lost", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13}])
	_sim.save()
	_check(FakeSim.saved.is_empty(), "a run that is over leaves no save")
	_sim.set_process(true)


func test_continue() -> void:
	var old := _new_paused_run()
	old.run_seed = 77
	old.steps = 345
	old.state.fall = 3
	_sim.save()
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


func test_opened_to_continue() -> void:
	var old := _new_paused_run()
	old.steps = 345
	_sim.save()
	await _reopen()
	screen.open_with({})
	_check(not _sim.is_running(), "nothing goes on by itself")
	screen.open_with({"continue": true})
	_check(_sim.step() == 345 and _sim.paused, "another screen can ask to continue")


func test_start_warns() -> void:
	_new_paused_run()
	_sim.save()
	await _reopen()
	await _tap(_centre("Start"))
	_check(not _sim.is_running() and "replace" in _text("Notice"), "Start warns before it replaces a saved run")
	_check("saved run" in _text("Start"), "the button says what pressing it again does")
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
		FakeSim.saved[SAVE_PATH] = reason
		await _reopen()
		_check(not _control("Continue").visible, "a save that is %s is not offered" % reason)
		_check("can't be opened" in _text("Notice") and _control("NoticePanel").visible, "the player is told why")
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


## Closes the game and opens it again, with whatever is saved now.
func _reopen(saving := true) -> void:
	var saved := FakeSim.saved.duplicate()
	_main.queue_free()
	await tree.process_frame
	await open_game()
	SimLink.saves_runs = saving
	FakeSim.saved = saved
	_sim.make_sim = func() -> Object: return FakeSim.new()
	screen.look_for_save()
	await tree.process_frame
