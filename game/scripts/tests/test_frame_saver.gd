extends "screen_test.gd"
## Fewer frames while nothing moves.


func test_a_pause_saves_frames() -> void:
	_new_paused_run()
	var saver: FrameSaver = _main.frame_saver
	# Other tests press keys that they never let go.
	saver.is_held = func() -> bool: return false
	var full := Engine.max_fps
	while not tree.get_processed_tweens().is_empty():
		await tree.process_frame
	saver._process(1.0)
	_check(not FrameSaver.saving, "a moment without input changes nothing")
	saver._process(1.0)
	_check(FrameSaver.saving and Engine.max_fps == FrameSaver.SLOW_RATE, "a pause without input saves frames")
	await _move_mouse(Vector2(300, 300))
	_check(not FrameSaver.saving and Engine.max_fps == full, "any input brings the full rate back")
	saver._process(2.0)
	_sim.set_paused(false)
	saver._process(0.0)
	_check(not FrameSaver.saving and Engine.max_fps == full, "so does going on")
	saver._process(9.0)
	_check(not FrameSaver.saving, "a run that goes on is never slowed")
	_sim.set_paused(true)
	var tween := screen.create_tween()
	tween.tween_interval(60.0)
	saver._process(9.0)
	_check(not FrameSaver.saving, "nor is an effect that began before the pause")
	tween.kill()
	_main.open_settings()
	await tree.process_frame
	saver.wake()
	saver._process(9.0)
	_check(FrameSaver.saving, "the settings save frames too")
	await _press_key(KEY_ESCAPE)
	await tree.process_frame
