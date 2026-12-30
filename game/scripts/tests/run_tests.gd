extends SceneTree
## Drives the main screen with real input events against a stand-in simulation.
## Run: godot --headless --path game --script res://scripts/tests/run_tests.gd

const LOG_FOLDER := "user://test_play_logs"

var _failed := 0
var _reached_end := false
var _errors := ErrorCounter.new()
var _main: Node3D
var _sim: SimLink
var _camera: MapCamera


## Has the same methods as the Rust class. Steps count up and crews move sideways. A test
## sets any other state it wants to see drawn.
class FakeSim:
	extends RefCounted
	var run_seed := 0
	var steps := 0
	var problem := ""
	## The last command, and the reason to refuse the next one.
	var command := {}
	var refusal := ""
	var state := {
		"map_size": 16384, "phase": "calm", "fall": 1, "last_fall": 6, "outcome": null,
		"metal": 40, "rare_metal": 5, "shield_metal_cost": 60, "shield_rare_metal_cost": 30,
		"treatment_cost": 5,
		"pad": {"x": 8192, "y": 8192, "radius": 640, "health": 100, "max_health": 100},
		"shields": [_shield(1, 8192, 6000)], "crews": [], "zones": [],
		"piles": [{"id": 4, "x": 6000, "y": 6000, "size": 2, "metal": 20, "rare_metal": 17, "heat": 3, "heat_percent": 81,
				"cools_at_step": 200, "rare_metal_after_cooling": 11}],
	}
	func start(value: int) -> String:
		run_seed = value
		for id: int in [1, 2, 3]:
			state.crews.append(_crew(id, 5500 + id * 1500))
		return problem
	func steps_per_second() -> int: return 20
	func platform_check() -> String: return "recording"
	func send(sent: Dictionary) -> Array:
		command = sent
		if not refusal.is_empty():
			return [{"type": "order_refused", "step": steps, "reason": refusal}]
		if sent.type == "move_crew":
			var crew: Dictionary = state.crews[sent.crew - 1]
			crew.target_x = sent.x
			crew.target_y = sent.y
			crew.task = "move"
			return [{"type": "crew_ordered", "step": steps, "crew": sent.crew, "task": "move", "x": sent.x, "y": sent.y}]
		return []
	func snapshot() -> Dictionary:
		return state.merged({"seed": str(run_seed), "step": steps, "phase_ends_at_step": steps + 1450})
	func step() -> int: return steps
	func checksum() -> String: return "%d-%d" % [run_seed, steps]
	func advance(count: int) -> Array:
		steps += count
		for crew: Dictionary in state.crews:
			crew.x = move_toward(crew.x, crew.target_x, 40 * count)
		return [{"type": "advanced", "step": steps}]
	func _crew(id: int, x: int) -> Dictionary:
		return {"id": id, "name": ["Anvil", "Bellows", "Crucible"][id - 1], "x": x, "y": 9500, "target_x": x,
				"target_y": 9500, "task": "idle", "can_be_treated": false, "health": 100, "max_health": 100}
	func _shield(id: int, x: int, y: int) -> Dictionary:
		return {"id": id, "x": x, "y": y, "radius": 1024, "health": 90, "max_health": 100, "ready_at_step": 0}


## Counts script errors anywhere in the game while the tests run.
class ErrorCounter:
	extends Logger
	var count := 0
	func _log_error(_function: String, _file: String, _line: int, _code: String, _rationale: String,
			_editor_notify: bool, error_type: int, _backtraces: Array[ScriptBacktrace]) -> void:
		if error_type == ERROR_TYPE_SCRIPT:
			count += 1


func _initialize() -> void:
	_remove_logs()
	OS.add_logger(_errors)
	# The window only accepts a size once it is running.
	await process_frame
	root.size = Vector2i(1280, 720)
	_main = load("res://scenes/main.tscn").instantiate()
	(_main.get_node("PlayLog") as PlayLog).folder = LOG_FOLDER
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
		_test_shield_orders,
		_test_treatment,
		_test_report,
		_test_play_log,
		_test_flashes,
		_test_frame_meter,
		_test_notice_waits,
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

	_remove_logs()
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
	_camera.look_at_ground(Vector3.ZERO)
	_sim.start(1)
	_check(_camera.ground_at(Vector2(640, 360)).distance_to(Vector3(128, 0, 128)) < 0.1, "a new run looks at the pad")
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
	await _tap(_centre("%More"))
	await process_frame
	await _tap(_centre("%Check"))
	_check("recording" in _text("%Status"), "the device check shows its checksum")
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
	_sim.send({"type": "move_crew", "crew": 2, "x": 0, "y": 0})
	_check(events.size() == 1 and events[0].step == 120, "an order is answered at once, even while paused")
	_sim.event_received.disconnect(listen)
	_sim.set_paused(true)
	_sim.set_process(true)
	_reached_end = true


func _test_crew_orders() -> void:
	var sim := _new_paused_run()
	var view: RegionView = _main.get_node("RegionView")
	var orders: Orders = _main.get_node("Orders")
	await process_frame
	await _tap(_on_screen(12000, 12000))
	_check("Choose a crew" in _text("%Notice"), "a tap with no crew chosen says what to do")
	_check(not _hud("%Shelter").is_visible_in_tree(), "crew orders need a chosen crew")

	await _tap(_centre("%Crews/Crew2"))
	_check(_pressed("%Crews/Crew2"), "a crew's button chooses it")
	await _tap(_on_screen(12000, 12000))
	_check(sim.command.type == "move_crew" and sim.command.crew == 2, "a tap on ground sends the chosen crew")
	_check(absi(sim.command.x - 12000) < 30 and absi(sim.command.y - 12000) < 30, "the crew goes where the tap was")
	_check(view._crews[2]._goal.visible, "the order shows on the map, even while paused")
	_check(not view._crews[1]._goal.visible, "only the chosen crew is sent")
	_check(not _main.get_node("Ground/Marker").visible, "an order takes away the tile marker")

	await _tap(_on_screen(6000, 6000))
	_check(sim.command.type == "gather" and sim.command.pile == 4, "a tap on metal gathers it")
	await _tap(_on_screen(8192, 6000))
	_check(sim.command.type == "repair_shield" and sim.command.shield == 1, "a tap on a shield repairs it")
	await _tap(_on_screen(8192, 8192))
	_check(sim.command.type == "shelter_crew" and sim.command.crew == 2, "a tap on the pad shelters")
	await _tap(_on_screen(8192 + 580, 8192))
	_check(sim.command.type == "shelter_crew", "a tap near the edge of the pad shelters too")
	sim.state.crews[0].merge({"x": 6000, "y": 6000, "target_x": 6000, "target_y": 6000}, true)
	await _tap(_on_screen(6000, 6000))
	_check(sim.command.type == "gather" and sim.command.crew == 2, "a second crew can gather where one works")
	await _tap(_centre("%RepairPad"))
	_check(sim.command.type == "repair_pad" and sim.command.crew == 2, "a button repairs the pad")
	await _tap(_centre("%Shelter"))
	_check(sim.command.type == "shelter_crew", "a button shelters")

	await _tap(_centre("%RepairShield"))
	_check(sim.command.type == "repair_shield", "a button repairs the closest damaged shield")
	sim.state.shields[0].y = 8192
	await _tap(_on_screen(8192, 8192))
	_check(sim.command.type == "shelter_crew", "a tap on the pad shelters, even with a shield on it")

	await _tap(_on_screen(10000, 9500))
	_check(orders.chosen_crew() == 3, "touching another crew chooses it instead")
	await _tap(_on_screen(10000, 9500) + Vector2(24, 0))
	_check(sim.command.type == "move_crew" and sim.command.crew == 3, "a chosen crew can be sent a short way")
	await _tap(_centre("%Crews/Crew3"))
	_check(not _pressed("%Crews/Crew3"), "a chosen crew's button lets it go")
	_reached_end = true


func _test_shield_orders() -> void:
	var sim := _new_paused_run()
	var orders: Orders = _main.get_node("Orders")
	await process_frame
	await _tap(_centre("%BuildShield"))
	_check(_pressed("%BuildShield"), "the shield button waits for a place")
	await _tap(_centre("%BuildShield"))
	orders.toggle_crew(1)
	for frame in 2:
		await process_frame
	var place := _centre("%BuildShield")
	await _tap(place)
	for frame in 2:
		await process_frame
	await _tap(place)
	_check(orders.choice == Orders.Choice.NOTHING, "a second tap in the same place puts the shield away")
	await _tap(place)
	await _tap(_on_screen(8192, 8192))
	_check(sim.command.type == "build_shield", "the next tap builds, even on the pad")
	_check(not _pressed("%BuildShield"), "one press builds one shield")
	await _tap(_on_screen(8192, 6000))
	_check(orders.chosen_shield() == 1, "touching a shield chooses it")
	_check(_hud("%Cancel").is_visible_in_tree(), "a chosen shield can be let go")
	sim.command = {}
	await _tap(_on_screen(8192, 6000))
	_check(sim.command.is_empty() and orders.chosen_shield() == 0, "touching it again leaves it in place")
	await _tap(_on_screen(8192, 6000))
	await _tap(_centre("%Cancel"))
	_check(sim.command.is_empty() and orders.chosen_shield() == 0, "Cancel leaves it in place")
	await _tap(_on_screen(8192, 6000))
	await _tap(_on_screen(10000, 9500))
	_check(sim.command.is_empty() and orders.chosen_crew() == 3, "touching a crew chooses the crew instead")
	orders.clear()
	var visitor: Dictionary = sim.state.crews[0]
	var home := Vector2i(visitor.x, visitor.y)
	visitor.merge({"x": 8192, "y": 6000, "target_x": 8192, "target_y": 6000}, true)
	_sim.advanced.emit(sim.steps)
	await _tap(_on_screen(8192, 6000))
	_check(orders.chosen_shield() == 1, "a crew standing at a shield does not hide it")
	await _tap(_on_screen(8192, 6000))
	_check(sim.command.is_empty() and orders.choice == Orders.Choice.NOTHING, "nor keep it from being let go")
	visitor.merge({"x": home.x, "y": home.y, "target_x": home.x, "target_y": home.y}, true)
	_sim.advanced.emit(sim.steps)
	await _tap(_on_screen(8192, 6000))
	await _tap(_on_screen(8192 + 640, 6000))
	_check(sim.command.get("type") == "move_shield", "a shield can be moved 10 metres")
	sim.command = {}
	sim.state.piles.append(sim.state.piles[0].merged({"id": 5, "x": 8192, "y": 8192}, true))
	orders.toggle_crew(1)
	for danger: Array in [["calm", "gather"], ["warning", "shelter_crew"], ["fall", "shelter_crew"]]:
		sim.state.phase = danger[0]
		_sim.advanced.emit(sim.steps)
		await _tap(_on_screen(8192, 8192))
		_check(sim.command.type == danger[1], "metal on the pad in the %s: %s" % danger)
	sim.state.phase = "calm"
	sim.state.piles.pop_back()
	orders.clear()
	_sim.advanced.emit(sim.steps)
	sim.command = {}
	await _tap(_centre("%BuildShield"))
	await _tap(_centre("%More"))
	await _tap(_on_screen(12000, 12000))
	_check(sim.command.is_empty(), "opening More puts away a new shield")
	await _tap(_centre("%More"))
	await process_frame
	await _tap(_on_screen(8192, 6000))
	await _tap(_on_screen(12000, 12000))
	_check(sim.command.type == "move_shield" and sim.command.shield == 1, "the next tap moves it")
	_check(orders.choice == Orders.Choice.NOTHING, "one choice moves a shield once")

	sim.refusal = "not_enough_metal"
	await _tap(_centre("%BuildShield"))
	await _tap(_on_screen(12000, 12000))
	_check("Not enough metal" in _text("%Notice"), "a refused order says why")
	_reached_end = true


func _test_treatment() -> void:
	var sim := _new_paused_run()
	var orders: Orders = _main.get_node("Orders")
	await process_frame
	await _tap(_on_screen(6000, 6000))
	_check("17 rare metal. Only 11 rare in 10 seconds" in _text("%Notice"), "metal says what cooling will take")
	orders.toggle_crew(1)
	_check(not _hud("%Treat").visible and _hud("%Shelter").visible, "a healthy crew takes orders")
	sim.state.crews[0].health = 0
	_sim.advanced.emit(sim.steps)
	_check(not _hud("%Treat").visible and not _hud("%Shelter").visible, "a crew that is down takes no orders")
	orders.clear()
	orders.toggle_crew(1)
	_check("once it is calm" in _text("%Notice"), "it says when treatment must wait")
	sim.state.crews[0].can_be_treated = true
	_sim.advanced.emit(sim.steps)
	_sim.event_received.emit({"type": "crew_awaits_treatment", "step": 1, "crew": 1, "x": 0, "y": 0, "rare_metal_cost": 5})
	_check("Anvil is down" in _text("%Notice") and "5 rare" in _text("%Notice"), "calm says who needs treatment, and the price")
	_sim.event_received.emit({"type": "crew_awaits_treatment", "step": 1, "crew": 2, "x": 0, "y": 0, "rare_metal_cost": 5})
	_check("Anvil and Bellows are down" in _text("%Notice"), "it names every crew that is down")
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "calm", "fall": 2, "ends_at_step": 9})
	_sim.event_received.emit({"type": "crew_awaits_treatment", "step": 1, "crew": 2, "x": 0, "y": 0, "rare_metal_cost": 5})
	_check("Bellows is down" in _text("%Notice"), "the next calm starts a new list")
	_check(_hud("%Treat").visible, "a crew that can be treated has a button for it")
	_check("5 rare" in _text("%Treat"), "the button shows the price")
	await process_frame
	await _tap(_centre("%Treat"))
	_check(sim.command.type == "treat_crew" and sim.command.crew == 1, "the button orders treatment, not %s" % sim.command)
	sim.refusal = "not_enough_rare_metal"
	await _tap(_centre("%Treat"))
	_check("Not enough rare metal" in _text("%Notice"), "a refused treatment says why")
	sim.state.outcome = "survived"
	_sim.advanced.emit(sim.steps)
	orders.clear()
	orders.toggle_crew(1)
	_check("run is over" in _text("%Notice"), "a finished run promises no treatment")
	_reached_end = true


func _test_report() -> void:
	var sim := _new_paused_run()
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 1, "ends_at_step": 9})
	_sim.event_received.emit({"type": "shield_held", "step": 1, "shield": 1, "zone": 1, "x": 0, "y": 0, "size": 1,
			"damage": 35, "health": 65})
	_sim.event_received.emit({"type": "crew_hurt", "step": 2, "crew": 1, "zone": 2, "x": 0, "y": 0, "size": 3,
			"damage": 120, "health": 0, "cover": "setting_up", "shield": 1})
	_sim.event_received.emit({"type": "pad_damaged", "step": 2, "zone": 3, "x": 0, "y": 0, "size": 2,
			"damage": 30, "health": 70, "cover": "none", "shield": null})
	_sim.event_received.emit({"type": "crew_saved", "step": 2, "crew": 2, "reason": "shield", "shield": 1, "zone": 3,
			"x": 0, "y": 0, "size": 2})
	_sim.event_received.emit({"type": "crew_saved", "step": 2, "crew": 3, "reason": "shelter", "shield": null, "zone": 3,
			"x": 0, "y": 0, "size": 2})
	_check(not _hud("%Report").visible, "the report waits for the fall to end")
	_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "salvage", "fall": 1, "ends_at_step": 9})
	_check(_hud("%Report").visible, "each fall ends with a report")
	var report := _text("%ReportText")
	_check("Anvil was knocked out by large slag: the shield there was still setting up." in report, "it says why a crew was hurt")
	_check("The pad lost 30 health to medium slag: no shield reached that far." in report, "it says why the pad was hit")
	_check("Shields saved Bellows." in report, "it says what shields saved")
	_check("Sheltering saved Crucible." in report, "it does not credit a shield for a sheltered crew")
	_check("stopped 1 piece" in report, "it says what shields did")
	_check("2 losses" in _text("%ReportTitle"), "its title sums it up")
	(_main.get_node("Orders") as Orders).toggle_crew(1)
	sim.command = {}
	for frame in 2:
		await process_frame
	await _tap(_centre("%ReportScroll"))
	await _tap(_centre("%Phase"))
	_check(sim.command.is_empty(), "taps on the panels do not reach the map")
	(_main.get_node("Orders") as Orders).clear()
	await process_frame
	await process_frame
	await _tap(_centre("%ReportButton"))
	_check(not _hud("%Report").visible, "the report can be closed")

	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 2, "ends_at_step": 9})
	_sim.event_received.emit({"type": "shield_failed", "step": 1, "shield": 1, "zone": 1, "x": 0, "y": 0, "size": 2,
			"damage": 20})
	root.size = Vector2i(640, 360)
	await process_frame
	_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "salvage", "fall": 2, "ends_at_step": 9})
	_check("shield broke" in _text("%ReportText"), "a broken shield counts as a loss")
	_check(not _hud("%ReportText").is_visible_in_tree(), "a low screen starts with one line")
	for width: int in [800, 640]:
		root.size = Vector2i(width, 360)
		for frame in 3:
			await process_frame
		_check(_hud("%Report").size.y < 90, "the closed report stays low at %d wide, not %d" % [width, _hud("%Report").size.y])
		for part: String in ["%Report", "%Pause", "%Crews", "%Shelter", "%BuildShield"]:
			_check(not _hud(part).is_visible_in_tree()
					or Rect2(0, 0, width, 360).encloses(_hud(part).get_global_rect()),
					"%s stays on a screen %d wide, not at %s" % [part, width, _hud(part).get_global_rect()])
	await _tap(_centre("%ReportButton"))
	_check(_hud("%ReportText").is_visible_in_tree(), "the line opens into the report")
	await _test_report_scrolls()
	root.size = Vector2i(1280, 720)
	await process_frame

	_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "warning", "fall": 3, "ends_at_step": 9})
	for hit: Array in [[20, "broken"], [20, "broken"], [10, "none"]]:
		_sim.event_received.emit({"type": "pad_damaged", "step": 3, "zone": 3, "x": 0, "y": 0, "size": 1,
				"damage": hit[0], "health": 0, "cover": hit[1], "shield": null})
	_sim.event_received.emit({"type": "crew_hurt", "step": 3, "crew": 1, "zone": 2, "x": 0, "y": 0, "size": 1,
			"damage": 5, "health": 95, "cover": "none", "shield": null})
	sim.state.outcome = "pad_lost"
	_sim.set_paused(false)
	_sim.event_received.emit({"type": "run_ended", "step": 4, "outcome": "pad_lost", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13})
	var end := _text("%ReportText")
	_check("4 rare metal, of 13" in end, "the end shows the score")
	_check("Fall 1 took 30 health from the pad: no shield reached that far." in end, "the end remembers earlier falls")
	_check("Fall 2" not in end, "it leaves out a fall that did not hurt the pad")
	_check("Fall 3 took 50 health from the pad: the shield there was already broken, and no shield reached that far."
			in end, "it adds up what one fall did, with each reason once")
	_check("The pad lost" not in end and "Anvil lost 5" in end, "it tells the rest of the last fall once")
	_check("lost in fall 3" in _text("%ReportTitle"), "the end says how the run went")
	_check(_sim.paused, "the run stops at its end")
	await _press_key(KEY_SPACE)
	_check("over" in _text("%Notice"), "Pause after the end says why it does nothing")
	await process_frame
	await _tap(_centre("%ReportButton"))
	_check(not _hud("%Report").visible and not _sim.paused, "Play again starts a new run")
	_sim.event_received.emit({"type": "run_ended", "step": 4, "outcome": "survived", "fall": 6, "rare_metal": 4,
			"rare_metal_gathered": 13})
	_check("never hurt" in _text("%ReportText"), "a new run forgets the last one's losses")
	_sim.start(1)
	_sim.set_paused(true)
	_reached_end = true


func _test_report_scrolls() -> void:
	(_main.get_node("Hud") as Hud).show_report("Fall 2", "One line.\n".repeat(20), false)
	var scroll: ScrollContainer = _hud("%ReportScroll")
	(_main.get_node("Hud") as Hud)._open_report(true)
	for frame in 3:
		await process_frame
	var place := _camera.position
	# Lets the engine treat this computer as one with a touch screen.
	Input.emulate_touch_from_mouse = true
	var from := scroll.get_global_rect().get_center()
	await _touch(0, from, true)
	for move in range(1, 6):
		await _slide(0, from + Vector2(0, -8 * move), Vector2(0, -8))
	await _touch(0, from + Vector2(0, -40), false)
	Input.emulate_touch_from_mouse = false
	_check(scroll.scroll_vertical > 0, "a finger scrolls the report")
	_check(_camera.position == place, "scrolling the report leaves the map alone")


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
			places.append(view._crews[1]._body.position.x)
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
	var sim := _new_paused_run()
	var view: RegionView = _main.get_node("RegionView")
	_check(_text("%Phase") == "Fall 1 of 6: warning in 1:13", "the wait for the warning is shown, not " + _text("%Phase"))
	sim.state.phase = "warning"
	sim.state.zones = [
		{"zone": 1, "x": 4096, "y": 4096, "radius": 768, "likely_size": 1, "blast_radius": 512},
		{"zone": 2, "x": 8192, "y": 4096, "radius": 768, "likely_size": 3, "blast_radius": 1536},
	]
	_sim.advanced.emit(sim.steps)
	_check("slag lands in" in _text("%Phase"), "the warning says when slag lands")
	_check(view._zones.size() == 2, "each landing zone is drawn")
	_check(view._zones[1].position.distance_to(Vector3(64, 0, 64)) < 1.0, "a zone is drawn where it is")
	sim.state.zones.remove_at(0)
	_sim.event_received.emit({"type": "slag_landed", "step": sim.steps, "zone": 1, "x": 4000, "y": 4000, "size": 1})
	_sim.event_received.emit({"type": "something_new", "step": sim.steps})
	_sim.advanced.emit(sim.steps)
	_check(view._zones.keys() == [2], "a zone goes once its slag is down")
	_check(view._shields[1]._dome.visible, "a working shield has a dome")
	sim.state.shields[0].ready_at_step = sim.steps + 100
	sim.state.crews[0].merge({"task": "shelter", "health": 0}, true)
	sim.state.crews[1].task = "shelter"
	_sim.advanced.emit(sim.steps)
	_check(not view._shields[1]._dome.visible, "a shield being set up has none")
	_check("Down" in _text("%Crews/Crew1") and "Safe" in _text("%Crews/Crew2"), "buttons say how crews are")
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
	await _tap(_centre("%More"))
	await process_frame
	await _tap(_centre("%Seed"))
	_check(_hud("%Seed").has_focus(), "touching the seed box selects it")
	await _tap(Vector2(640, 300))
	_check(not _hud("%Seed").has_focus(), "touching the map leaves the seed box")
	_reached_end = true


func _test_touch_target_sizes() -> void:
	_new_paused_run()
	var orders: Orders = _main.get_node("Orders")
	var hud: Hud = _main.get_node("Hud")
	# A small phone held upright, then sideways.
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		root.size = size
		orders.clear()
		orders.toggle_crew(1)
		hud.show_report("Fall 1", "One line.\n".repeat(9), false)
		hud._open_report(true)
		await _check_controls_fit("orders at %s" % size)
		(_hud("%More") as Button).button_pressed = true
		await _check_controls_fit("setup at %s" % size)
		(_hud("%More") as Button).button_pressed = false
	_reached_end = true


func _check_controls_fit(when: String) -> void:
	for frame in 3:
		await process_frame
	var count := 0
	for control: Control in _main.find_children("*", "Control", true, false):
		if not control.is_visible_in_tree() or not (control is Button or control is LineEdit):
			continue
		count += 1
		var rect := control.get_global_rect()
		_check(rect.size.x >= 48 and rect.size.y >= 48, "%s is finger sized: %s" % [control.name, when])
		_check(root.get_visible_rect().encloses(rect), "%s is on screen: %s" % [control.name, when])
	_check(count >= 8, "the controls are there: %s" % when)


func _test_play_log() -> void:
	var play_log: PlayLog = _main.get_node("PlayLog")
	_remove_logs()
	play_log._runs = 0
	var sim := _new_paused_run()
	_sim.send({"type": "move_crew", "crew": 1, "x": 12000, "y": 9000})
	_sim.set_speed(4)
	_sim.event_received.emit({"type": "run_ended", "step": 4, "outcome": "pad_lost", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13})
	await process_frame
	await _tap(_centre("%ReportButton"))
	_sim.set_paused(true)
	var lines: Array[Dictionary] = []
	for line in play_log.text().strip_edges().split("\n"):
		lines.append(JSON.parse_string(line))
	_check(lines[0].type == "run_started" and lines[0].seed == "1", "a log starts with the seed")
	var orders := lines.filter(func(line: Dictionary) -> bool: return line.type == "order")
	_check(orders.size() == 1 and orders[0].order.x == 12000 and orders[0].order.step == sim.steps,
			"a log has each order and its step")
	var paces := lines.filter(func(line: Dictionary) -> bool: return line.type == "pace")
	_check(paces.any(func(line: Dictionary) -> bool: return line.speed == 4), "a log has each change of speed")
	var types := lines.map(func(line: Dictionary) -> String: return line.type)
	var end := types.find("run_ended")
	_check(end > 0 and types.find("play_again") > end and types.rfind("run_started") > end,
			"a log says how the run ended, and that another was started")
	await process_frame
	await _tap(_centre("%More"))
	await process_frame
	await _tap(_centre("%CopyLog"))
	_check("play log" in _text("%Notice"), "copying a log is answered")
	await _tap(_centre("%More"))
	var other := LOG_FOLDER.path_join("notes.txt")
	FileAccess.open(other, FileAccess.WRITE).store_string("not a log")
	for day in PlayLog.KEPT_FILES:
		FileAccess.open(LOG_FOLDER.path_join("2999-01-%02dT00-00-00_000.jsonl" % (day + 1)), FileAccess.WRITE)
	_sim.start(77)
	_check('"seed":"77"' in play_log.text(), "the log of this run is kept when the clock was set back")
	for file in play_log._saved_files():
		DirAccess.remove_absolute(file)
	for run in PlayLog.KEPT_FILES + 3:
		_sim.start(run)
	_check(FileAccess.file_exists(other) and "not a log" not in play_log.text(), "other files are left alone")
	_check(play_log._saved_files().size() == PlayLog.KEPT_FILES, "old logs are removed")
	_check('"seed":"%d"' % (PlayLog.KEPT_FILES + 2) in play_log.text(), "the newest log is kept")
	play_log._runs = 0
	_check(play_log.text().count("run_started") == 3, "runs from before the game was closed can be copied")
	_sim.set_speed(1)
	_reached_end = true


func _remove_logs() -> void:
	for file in DirAccess.get_files_at(LOG_FOLDER):
		DirAccess.remove_absolute(LOG_FOLDER.path_join(file))
	DirAccess.remove_absolute(LOG_FOLDER)


func _test_flashes() -> void:
	_new_paused_run()
	var view: RegionView = _main.get_node("RegionView")
	FlashLimit.reset()
	var flashes: Node3D = view._flashes
	var before := flashes.get_child_count()
	_sim.event_received.emit({"type": "crew_hurt", "step": 1, "crew": 1, "x": 4000, "y": 4000, "size": 1,
			"cover": "none", "damage": 5, "health": 9})
	_sim.event_received.emit({"type": "shield_held", "step": 1, "shield": 1, "zone": 8, "x": 4000, "y": 4000, "size": 2,
			"health": 10})
	for slag in 6:
		_sim.event_received.emit({"type": "slag_landed", "step": 1, "zone": 9, "x": 4000, "y": 4000, "size": 3})
	_check(flashes.get_child_count() - before == 3, "balls and rings share a limit of three a second")
	_sim.event_received.emit({"type": "crew_ordered", "step": 1, "crew": 1, "x": 5000, "y": 4000, "task": "move"})
	_check(flashes.get_child_count() - before == 3, "a ring past the limit is not drawn")
	_check(view.get_children().any(func(node: Node) -> bool: return node is MapLabel and node.text == "On the way"),
			"an order past the limit is answered in words")
	for repair in 6:
		_sim.event_received.emit({"type": "pad_repaired", "step": 1, "crew": 1, "x": 4000, "y": 4000, "health": 9})
	_check(flashes.get_child_count() - before == 3 and view._glows.size() == 1, "repairs keep one steady ring")
	FlashLimit.reset()
	_sim.event_received.emit({"type": "slag_landed", "step": 1, "zone": 9, "x": 4000, "y": 4000, "size": 3})
	_check(flashes.get_child_count() - before == 4, "a later landing is bright again")
	_reached_end = true


func _test_frame_meter() -> void:
	var meter := FrameMeter.new()
	meter.add_frame(1_000_000, 90_000)
	for frame in 5:
		meter.add_frame(2_000_000 + frame * 16_000, 16_000)
	_check("slowest 90 ms" in meter.describe(), "it shows the slowest frame, not " + meter.describe())
	meter.add_frame(11_500_000, 17_000)
	_check("slowest 17 ms" in meter.describe(), "it forgets frames older than 10 seconds")
	meter.free()
	_reached_end = true


func _test_notice_waits() -> void:
	_new_paused_run()
	var hud: Hud = _main.get_node("Hud")
	var timer: Timer = hud.get_node("%NoticeTimer")
	hud.show_notice("Wait for me.")
	timer.start(0.05)
	await create_timer(0.2).timeout
	_check(_hud("%Notice").visible, "a message waits while the game is paused")
	_sim.set_paused(false)
	await create_timer(0.2).timeout
	_check(not _hud("%Notice").visible, "it goes once the game goes on")
	_sim.set_paused(true)
	hud.show_notice("The run is over.")
	timer.start(0.05)
	hud.show_report("Over", "", true)
	await create_timer(0.2).timeout
	_check(not _hud("%Notice").visible, "a message goes once the run is over")
	_reached_end = true


func _new_paused_run() -> FakeSim:
	_sim.make_sim = func() -> Object: return FakeSim.new()
	_sim.start(1)
	_sim.set_paused(true)
	return _sim._sim


## Where a simulation position is on the screen.
func _on_screen(x: int, y: int) -> Vector2:
	return _camera.unproject_position(Ground.to_world(x, y))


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


func _slide(index: int, to: Vector2, relative := Vector2.ZERO) -> void:
	var event := InputEventScreenDrag.new()
	event.index = index
	event.position = to
	event.relative = relative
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
