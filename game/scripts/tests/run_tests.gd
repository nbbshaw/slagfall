extends SceneTree
## Drives the main screen with real input events against a stand-in simulation.
## Run: godot --headless --path game --script res://scripts/tests/run_tests.gd

var _failed := 0
var _reached_end := false
var _errors := ErrorCounter.new()
var _main: Node3D
var _sim: SimLink
var _camera: MapCamera


## Has the same methods as the Rust class. Steps count up and orders are accepted, but
## crews only move sideways, and a test sets any other state it wants to see drawn.
class FakeSim:
	extends RefCounted
	var run_seed := 0
	var steps := 0
	var phase := "calm"
	var crews: Array[Dictionary] = []
	var zones: Array[Dictionary] = []
	func start(value: int) -> void:
		run_seed = value
		for id: int in [1, 2, 3]:
			var x := 6000 + id * 1000
			crews.append({"id": id, "x": x, "y": 8192, "target_x": x, "target_y": 8192})
	func steps_per_second() -> int: return 20
	func platform_check() -> String: return "recording"
	func send(command: Dictionary) -> Array:
		for crew in crews:
			if crew.id == command.crew:
				crew.target_x = command.x
				crew.target_y = command.y
				return [{"type": "crew_ordered", "step": steps, "crew": crew.id, "x": command.x, "y": command.y}]
		return [{"type": "order_refused", "step": steps, "reason": "no_such_crew"}]
	func snapshot() -> Dictionary:
		return {"seed": str(run_seed), "step": steps, "map_size": 16384, "phase": phase, "fall": 1,
				"phase_ends_at_step": steps + 1450, "crews": crews, "zones": zones}
	func step() -> int: return steps
	func checksum() -> String: return "%d-%d" % [run_seed, steps]
	func advance(count: int) -> Array:
		steps += count
		for crew in crews:
			crew.x = move_toward(crew.x, crew.target_x, 40 * count)
		return [{"type": "advanced", "step": steps}]


## Counts script errors anywhere in the game while the tests run.
class ErrorCounter:
	extends Logger
	var count := 0
	func _log_error(_function: String, _file: String, _line: int, _code: String, _rationale: String,
			_editor_notify: bool, error_type: int, _backtraces: Array[ScriptBacktrace]) -> void:
		if error_type == ERROR_TYPE_SCRIPT:
			count += 1


func _initialize() -> void:
	OS.add_logger(_errors)
	# The window only accepts a size once it is running.
	await process_frame
	root.size = Vector2i(1280, 720)
	_main = load("res://scenes/main.tscn").instantiate()
	root.add_child(_main)
	_sim = _main.get_node("SimLink")
	_camera = _main.get_node("MapCamera")
	await process_frame
	await process_frame

	var tests: Array[Callable] = [
		_test_without_simulation,
		_test_run_controls,
		_test_steps_follow_time,
		_test_crew_orders,
		_test_smooth_movement,
		_test_fall,
		_test_touch_camera,
		_test_mouse_camera,
		_test_seed_box,
		_test_touch_target_sizes,
	]
	for test in tests:
		_reached_end = false
		await test.call()
		# A script error stops a test early without any other sign.
		_check(_reached_end, "%s ran to its end" % test.get_method())
	_check(_errors.count == 0, "no script errors, not %d" % _errors.count)

	print("Failed checks: %d" % _failed)
	quit(1 if _failed else 0)


func _test_without_simulation() -> void:
	_sim.make_sim = func() -> Object: return null
	await _tap(_centre("%Pause"))
	_check("Press Start" in _text("%Notice"), "Pause says why it did nothing")
	await _tap(_centre("%Start"))
	_check(not _sim.is_running(), "nothing runs without the library")
	_check("not built" in _text("%Notice"), "the player is told why Start did nothing")
	_reached_end = true


func _test_run_controls() -> void:
	_sim.make_sim = func() -> Object: return FakeSim.new()
	await _tap(_centre("%Start"))
	_check(_sim.is_running() and not _sim.paused, "touching Start starts a run")
	_check(not _hud("%Notice").visible, "starting takes away the last notice")
	await _tap(_centre("%Pause"))
	_check(_sim.paused, "touching Pause pauses once")
	_check(_text("%Pause") == "Resume", "Pause turns into Resume")
	var before := _sim.step()
	_sim._process(0.2)
	_check(_sim.step() == before, "a paused run does not advance")
	await _click(_centre("%Pause"))
	_check(not _sim.paused, "clicking Resume resumes")
	await _click(_centre("%Speed4"))
	_check(_sim.speed == 4, "clicking 4x sets the speed")
	await _press_key(KEY_SPACE)
	_check(_sim.paused, "Space pauses")
	await _press_key(KEY_2)
	_check(_sim.speed == 2, "the 2 key sets 2x")
	await _tap(_centre("%Check"))
	_check(_text("%Checksum") == "recording", "the device check shows its checksum")
	_reached_end = true


func _test_steps_follow_time() -> void:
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
	_sim.send({"type": "move_crew", "crew": 9, "x": 0, "y": 0})
	_check(events.size() == 1 and events[0].step == 120, "an order is answered at once, even while paused")
	_sim.event_received.disconnect(listen)
	_sim.set_paused(true)
	_sim.set_process(true)
	_reached_end = true


func _test_crew_orders() -> void:
	var view: RegionView = _main.get_node("RegionView")
	_sim.start(1)
	_sim.set_paused(true)
	await process_frame
	await _tap(Vector2(640, 250))
	_check("Choose a crew" in _text("%Notice"), "a tap with no crew chosen says what to do")

	await _tap(_centre("%Crews/Crew2"))
	_check(_pressed("%Crews/Crew2"), "a crew's button chooses it")
	var tap := Vector2(700, 250)
	var ordered := Ground.to_units(_camera.ground_at(tap))
	await _tap(tap)
	var crew: Dictionary = _sim.snapshot().crews[1]
	_check(Vector2i(crew.target_x, crew.target_y) == ordered, "a tap sends the crew there, even while paused")
	_check(view._crews[2].goal.visible, "the order shows on the map")
	_check(not view._crews[1].goal.visible, "only the chosen crew is sent")

	var on_screen := _camera.unproject_position(view.crew_position(3))
	await _tap(on_screen)
	_check(_pressed("%Crews/Crew3") and not _pressed("%Crews/Crew2"), "touching a crew chooses it instead")
	await _tap(on_screen + Vector2(20, 0))
	_check(_pressed("%Crews/Crew3") and view._crews[3].goal.visible, "a chosen crew can be sent a short way")
	await _tap(_centre("%Crews/Crew3"))
	_check(not _pressed("%Crews/Crew3"), "a chosen crew's button lets it go")
	_check(not _main.get_node("Ground/Marker").visible, "an order takes away the tile marker")
	_reached_end = true


func _test_smooth_movement() -> void:
	var view: RegionView = _main.get_node("RegionView")
	_sim.set_process(false)
	for speed: int in SimLink.SPEEDS:
		_sim.start(1)
		_sim.set_speed(speed)
		_sim.send({"type": "move_crew", "crew": 1, "x": 16000, "y": 8192})
		var places: Array[float] = []
		for frame in 40:
			_sim._process(1.0 / 32.0)
			places.append(view.crew_position(1).x)
		# 40 units a step at 20 steps a second.
		var expected := 40.0 / Ground.UNITS_PER_METRE * 20.0 * speed / 32.0
		var even := true
		for frame in range(10, 40):
			even = even and absf(places[frame] - places[frame - 1] - expected) < 0.01
		_check(even, "a crew moves evenly at %dx" % speed)
	_sim.set_speed(1)
	_sim.set_paused(true)
	_sim.set_process(true)
	_reached_end = true


func _test_fall() -> void:
	var view: RegionView = _main.get_node("RegionView")
	_check(_text("%Phase") == "Fall 1: warning in 1:13", "the wait for the warning is shown, not " + _text("%Phase"))
	var sim: FakeSim = _sim._sim
	sim.phase = "warning"
	sim.zones = [
		{"zone": 1, "x": 4096, "y": 4096, "radius": 768, "likely_size": 1},
		{"zone": 2, "x": 8192, "y": 4096, "radius": 768, "likely_size": 3},
	]
	_sim.advanced.emit(sim.steps)
	_check("slag lands in" in _text("%Phase"), "the warning says when slag lands")
	_check(view._zones.size() == 2, "each landing zone is drawn")
	_check(view._zones[1].position.distance_to(Vector3(64, 0, 64)) < 1.0, "a zone is drawn where it is")
	sim.zones.remove_at(0)
	_sim.event_received.emit({"type": "slag_landed", "step": sim.steps, "zone": 1, "x": 4000, "y": 4000, "size": 1})
	_sim.event_received.emit({"type": "something_new", "step": sim.steps})
	_sim.advanced.emit(sim.steps)
	_check(view._zones.keys() == [2], "a zone goes once its slag is down")
	_check(view._craters.get_child_count() == 1, "slag leaves a mark")
	_sim.start(1)
	await process_frame
	_check(view._zones.is_empty() and view._craters.get_child_count() == 0, "a new run starts on clean ground")
	_reached_end = true


func _test_touch_camera() -> void:
	var taps: Array[Vector3] = []
	var listen := func(point: Vector3) -> void: taps.append(point)
	_camera.ground_tapped.connect(listen)
	var from := Vector2(600, 300)
	var to := Vector2(700, 360)

	var grabbed := _camera.ground_at(from)
	await _touch(0, from, true)
	await _slide(0, to)
	_check(_camera.ground_at(to).distance_to(grabbed) < 0.05, "the ground stays under the finger")
	await _touch(0, to, false)
	_check(taps.is_empty(), "a drag is not a tap")

	var height := _camera.position.y
	await _touch(0, Vector2(600, 360), true)
	await _touch(1, Vector2(680, 360), true)
	var middle := _camera.ground_at(Vector2(640, 360))
	await _slide(0, Vector2(560, 360))
	await _slide(1, Vector2(720, 360))
	_check(_camera.position.y < height * 0.6, "spreading two fingers zooms in")
	_check(_camera.ground_at(Vector2(640, 360)).distance_to(middle) < 0.1, "a pinch zooms about its middle")
	await _touch(1, Vector2(720, 360), false)
	await _touch(0, Vector2(560, 360), false)
	_check(taps.is_empty(), "a pinch is not a tap")

	await _tap(from)
	_check(taps.size() == 1, "one touch is one tap, not %d" % taps.size())
	_check(_main.get_node("Ground/Marker").visible, "a tap marks the tile")

	await _touch(0, from, true)
	await _touch(0, _centre("%Start"), false)
	var place := _camera.position
	await _slide(0, to)
	_check(_camera.position == place, "a drag that ends over a button still ends")

	await _touch(0, from, true)
	await _slide(0, to)
	place = _camera.position
	await _slide(0, _centre("%Start"))
	_check(_camera.position != place, "a drag keeps going over a button")
	await _touch(0, _centre("%Start"), false)

	_camera.look_at_ground(Vector3.ZERO)
	_camera.zoom_at(Vector2(640, 360), 100.0)
	await _tap(Vector2(20, 300))
	_check("outside the map" in _text("%Notice"), "a tap outside the map is answered")
	_camera.zoom_at(Vector2(640, 360), 0.5)
	_camera.ground_tapped.disconnect(listen)
	_reached_end = true


func _test_mouse_camera() -> void:
	var height := _camera.position.y
	await _mouse_button(Vector2(640, 300), MOUSE_BUTTON_WHEEL_DOWN, true)
	_check(_camera.position.y > height, "the wheel zooms out")

	_camera.look_at_ground(Vector3(128, 0, 128))
	var marker: Node3D = _main.get_node("Ground/Marker")
	marker.hide()
	await _mouse_button(Vector2(640, 300), MOUSE_BUTTON_LEFT, true)
	await _mouse_button(Vector2(640, 300), MOUSE_BUTTON_WHEEL_UP, true)
	await _mouse_button(Vector2(640, 300), MOUSE_BUTTON_WHEEL_UP, false)
	_check(not marker.visible, "the wheel does not end a press")
	var place := _camera.position
	await _move_mouse(Vector2(700, 340))
	_check(_camera.position != place, "a drag goes on after the wheel turns")
	await _mouse_button(Vector2(700, 340), MOUSE_BUTTON_LEFT, false)
	place = _camera.position
	await _move_mouse(Vector2(640, 300))
	_check(_camera.position == place, "releasing the button ends the drag")

	_camera.look_at_ground(Vector3(-900, 0, 900))
	_check(_camera.ground_at(Vector2(640, 360)).distance_to(Vector3(0, 0, 256)) < 0.1, "the view stays on the map")
	_reached_end = true


func _test_seed_box() -> void:
	await _tap(_centre("%Seed"))
	_check(_hud("%Seed").has_focus(), "touching the seed box selects it")
	await _tap(Vector2(640, 300))
	_check(not _hud("%Seed").has_focus(), "touching the map leaves the seed box")
	_reached_end = true


func _test_touch_target_sizes() -> void:
	# A small phone held upright, then sideways.
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		root.size = size
		await process_frame
		await process_frame
		for control: Control in _hud("%Start").get_parent().get_children() + _hud("%Crews").get_children():
			var rect := control.get_global_rect()
			_check(rect.size.x >= 48 and rect.size.y >= 48, "%s is finger sized at %s" % [control.name, size])
			_check(Rect2(Vector2.ZERO, size).encloses(rect), "%s is on screen at %s" % [control.name, size])
	_reached_end = true


func _check(ok: bool, what: String) -> void:
	if not ok:
		_failed += 1
		printerr("FAILED: " + what)


func _hud(path: String) -> Control:
	return _main.get_node(path)


func _text(path: String) -> String:
	return _hud(path).get("text")


func _pressed(path: String) -> bool:
	return (_hud(path) as Button).button_pressed


func _centre(path: String) -> Vector2:
	return _hud(path).get_global_rect().get_center()


func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()
	await process_frame


func _touch(index: int, at: Vector2, pressed: bool) -> void:
	var event := InputEventScreenTouch.new()
	event.index = index
	event.position = at
	event.pressed = pressed
	await _send(event)


func _slide(index: int, to: Vector2) -> void:
	var event := InputEventScreenDrag.new()
	event.index = index
	event.position = to
	await _send(event)


func _tap(at: Vector2) -> void:
	await _touch(0, at, true)
	await _touch(0, at, false)


func _mouse_button(at: Vector2, button: MouseButton, pressed: bool) -> void:
	var event := InputEventMouseButton.new()
	event.position = at
	event.global_position = at
	event.button_index = button
	event.pressed = pressed
	await _send(event)


func _move_mouse(to: Vector2) -> void:
	var event := InputEventMouseMotion.new()
	event.position = to
	event.global_position = to
	await _send(event)


func _click(at: Vector2) -> void:
	await _mouse_button(at, MOUSE_BUTTON_LEFT, true)
	await _mouse_button(at, MOUSE_BUTTON_LEFT, false)


func _press_key(key: Key) -> void:
	for pressed: bool in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = key
		event.keycode = key
		event.pressed = pressed
		await _send(event)
