extends "screen_test.gd"
## The tools for testers.


func test_play_log() -> void:
	remove_logs()
	play_log._runs = 0
	var sim := _new_paused_run()
	_sim.send({"type": "move_crew", "crew": 1, "x": 12000, "y": 9000})
	_sim.set_speed(4)
	_sim.event_received.emit({"type": "run_ended", "step": 4, "outcome": "pad_lost", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13})
	await tree.process_frame
	await _tap(_centre("ReportButton"))
	_sim.set_paused(true)
	var lines: Array[Dictionary] = []
	for line in play_log.text().strip_edges().split("\n"):
		lines.append(JSON.parse_string(line))
	_check(lines[0].type == "run_started" and lines[0].seed == "1", "a log starts with the seed")
	var orders := lines.filter(func(line: Dictionary) -> bool: return line.type == "order")
	_check(orders.size() == 1 and orders[0].order.x == 12000 and orders[0].order.step == sim.steps,
			"a log has each order and its step")
	_check(orders[0].view.distance == roundi(_camera.distance()), "a log has how close the player was looking")
	var paces := lines.filter(func(line: Dictionary) -> bool: return line.type == "pace")
	_check(paces.any(func(line: Dictionary) -> bool: return line.speed == 4), "a log has each change of speed")
	var types := lines.map(func(line: Dictionary) -> String: return line.type)
	var end := types.find("run_ended")
	_check(end > 0 and types.find("play_again") > end and types.rfind("run_started") > end,
			"a log says how the run ended, and that another was started")
	await tree.process_frame
	await _tap(_centre("More"))
	await tree.process_frame
	await _tap(_centre("CopyLog"))
	_check("play log" in _text("Notice"), "copying a log is answered")
	await _tap(_centre("More"))
	var other := LOG_FOLDER.path_join("notes.txt")
	FileAccess.open(other, FileAccess.WRITE).store_string("not a log")
	for day in PlayLog.KEPT_RUNS:
		FileAccess.open(LOG_FOLDER.path_join("2999-01-%02dT00-00-00_000.jsonl" % (day + 1)), FileAccess.WRITE)
	_sim.start(77)
	_check('"seed":"77"' in play_log.text(), "the log of this run is kept when the clock was set back")
	for file in play_log._saved_files():
		DirAccess.remove_absolute(file)
	for run in PlayLog.KEPT_RUNS + 3:
		_sim.start(run)
	_check(FileAccess.file_exists(other) and "not a log" not in play_log.text(), "other files are left alone")
	_check(play_log._saved_files().size() == PlayLog.KEPT_RUNS, "old logs are removed")
	_check('"seed":"%d"' % (PlayLog.KEPT_RUNS + 2) in play_log.text(), "the newest log is kept")
	play_log._runs = 0
	_check(play_log.text().count("run_started") == 3, "runs from before the game was closed can be copied")
	_sim.set_speed(1)


func test_a_run_in_parts() -> void:
	remove_logs()
	_new_paused_run()
	_sim.start(41)
	for part in PlayLog.KEPT_RUNS + 2:
		_sim.save()
		_sim.continue_run()
	# As after the game was closed and opened. Names made in the same second still need the count.
	var runs := play_log._runs
	play_log._runs = 0
	var text := play_log.text()
	play_log._runs = runs
	_check('"seed":"41","' in text and text.count('"continued":true') == PlayLog.KEPT_RUNS + 2,
			"copying takes every part of a run that was continued often")
	_check(text.count('"continued":false') == 2, "and the runs before it")
	for run in PlayLog.KEPT_RUNS:
		_sim.start(100 + run)
	_check('"continued":true' not in "".join(play_log._saved_files().map(FileAccess.get_file_as_string)),
			"the parts of an old run are removed together")


func test_frame_meter() -> void:
	var meter := FrameMeter.new()
	meter.add_frame(1_000_000, 90_000)
	for frame in 5:
		meter.add_frame(2_000_000 + frame * 16_000, 16_000)
	_check("slowest 90 ms" in meter.describe(), "it shows the slowest frame, not " + meter.describe())
	meter.add_frame(11_500_000, 17_000)
	_check("slowest 17 ms" in meter.describe(), "it forgets frames older than 10 seconds")
	meter.free()
