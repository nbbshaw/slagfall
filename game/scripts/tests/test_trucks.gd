extends "screen_test.gd"
## Buying, driving, leaving and repairing trucks, and carrying metal home.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360), Vector2i(890, 400)]


class TruckSim:
	extends FakeSim

	func _init() -> void:
		state["trucks"] = {"truck_metal_cost": 50, "road_speed_percent": 300, "open_speed_percent": 150,
				"damage_per_size": 30, "placed": []}
		state["metal"] = 200

	func add(id: int, at: Vector2i, health := 60, driver: Variant = null) -> void:
		# A new list, because the real simulation never changes a snapshot it has given.
		state.trucks = state.trucks.merged({"placed": state.trucks.placed + [
				{"id": id, "x": at.x, "y": at.y, "health": health, "max_health": 60, "driver": driver}]}, true)

	func load_up(crew: int, metal: int, rare: int, leave_by: Variant = null) -> void:
		for one: Dictionary in state.crews:
			if not one.has("load"):
				one["load"] = {"metal": 0, "rare_metal": 0, "most": 30, "leave_by_step": null}
		state.crews[crew - 1].load = {"metal": metal, "rare_metal": rare, "most": 30, "leave_by_step": leave_by}

	func send(sent: Dictionary) -> Array:
		command = sent
		if sent.type == "build_truck":
			add(1, Vector2i(8192, 8192))
			return [{"type": "truck_built", "step": steps, "truck": 1, "x": 8192, "y": 8192, "metal": 50}]
		if sent.type in ["take_truck", "leave_truck", "repair_truck"]:
			return []
		return super(sent)


func test_hidden_while_the_feature_is_off() -> void:
	_new_paused_run()
	orders.toggle_crew(1)
	await tree.process_frame
	for button: String in ["NewTruck", "RideTruck", "RepairTruck"]:
		_check(not _control(button).is_visible_in_tree(), "no %s without trucks" % button)
	await _press_key(KEY_P)
	_check(orders.choice == Orders.Choice.CREW, "and the key does nothing")


func test_buy_and_drive() -> void:
	var sim := _truck_run()
	await tree.process_frame
	(_control("NewTruck") as Button).pressed.emit()
	_check(_control("TruckPanel").is_visible_in_tree(), "the offer says first what a truck gives")
	var words := _panel_words()
	_check("every crew" in words and "Trucks: 0. Crews: 3" in words, "and that every crew should have one: " + words)
	_check("3×" in words and "1.5×" in words, "and how fast it is")
	(_control("BuyTruck") as Button).pressed.emit()
	_check(sim.command.get("type") != "build_truck", "a hasty second press buys nothing")
	await _wait_out()
	(_control("BuyTruck") as Button).pressed.emit()
	_check(_was_sent(sim, {"type": "build_truck"}), "Buy pays for it")
	await tree.process_frame
	await tree.process_frame
	_check(hud.notice.is_visible_in_tree() and "drive" in _notice(), "then it asks for a driver")
	orders.toggle_crew(2)
	await tree.process_frame
	_check(_was_sent(sim, {"type": "take_truck", "crew": 2, "truck": 1}), "the next crew goes to it: %s" % sim.command)


func test_price_with_rare_metal() -> void:
	var sim := _truck_run()
	sim.state.trucks["truck_rare_metal_cost"] = 30
	sim.state.rare_metal = 29
	_show(sim)
	await tree.process_frame
	var offer := _control("NewTruck") as Button
	_check("50 + ◆30" in offer.text, "the button has both: " + offer.text)
	_check(offer.disabled and offer.get_meta(&"why") == tr("screen.refused.not_enough_rare_metal"), "and is grey without enough rare metal")
	sim.state.rare_metal = 30
	_show(sim)
	await tree.process_frame
	offer.pressed.emit()
	var buy := _control("BuyTruck") as Button
	_check(not buy.disabled and "50 + ◆30" in buy.text, "so has the one that pays: " + buy.text)


func test_offer_closes() -> void:
	var sim := _truck_run()
	await tree.process_frame
	(_control("NewTruck") as Button).pressed.emit()
	orders.tap(Ground.to_world(5000, 5000), _camera.unproject_position)
	_check(not _control("TruckPanel").visible and sim.command.get("type") != "move_crew", "a tap on the map puts the offer away")
	(_control("NewTruck") as Button).pressed.emit()
	(_control("NewTruck") as Button).pressed.emit()
	_check(not _control("TruckPanel").visible, "and so does a second press")
	sim.state.metal = 40
	_show(sim)
	_check((_control("NewTruck") as Button).disabled, "it is grey while it cannot be paid")


func test_crew_takes_leaves_and_repairs() -> void:
	var sim := _truck_run()
	sim.add(1, Vector2i(3000, 9500))
	sim.add(2, Vector2i(9000, 9500))
	sim.add(3, Vector2i(7100, 9500), 0)
	_show(sim)
	orders.toggle_crew(1)
	_check(_control("RideTruck").visible and _text("RideTruck") == "trucks.take", "a crew on foot can take a truck")
	(_control("RideTruck") as Button).pressed.emit()
	_check(_was_sent(sim, {"type": "take_truck", "crew": 1, "truck": 2}), "the closest one that works: %s" % sim.command)
	orders.toggle_crew(1)
	(_control("RepairTruck") as Button).pressed.emit()
	_check(_was_sent(sim, {"type": "repair_truck", "crew": 1, "truck": 3}), "or repair one: %s" % sim.command)
	orders.toggle_crew(1)
	sim.state.crews[0].merge({"task": "repair_truck", "target_x": 7100, "target_y": 9500}, true)
	_show(sim)
	_check((_control("RepairTruck") as Button).disabled, "one that is on it already needs no order")
	sim.state.trucks = sim.state.trucks.merged({"placed": [
			{"id": 1, "x": 7000, "y": 9500, "health": 60, "max_health": 60, "driver": 1},
			{"id": 3, "x": 7100, "y": 9500, "health": 0, "max_health": 60, "driver": null}]}, true)
	_show(sim)
	_check(_text("RideTruck") == "trucks.leave", "a driver can get out")
	_check((_control("RepairTruck") as Button).disabled, "and repairs no other truck")
	await _press_key(KEY_O)
	_check(_was_sent(sim, {"type": "leave_truck", "crew": 1}), "also with a key")
	orders.toggle_crew(1)
	sim.state.crews[0].health = 0
	_show(sim)
	_check((_control("RideTruck") as Button).disabled and _control("RideTruck").get_meta(&"why") == tr("trucks.none_free"), "a crew that is down can do neither")


func test_taps() -> void:
	var sim := _truck_run()
	sim.add(1, Vector2i(5000, 11000))
	sim.add(2, Vector2i(11000, 11500), 0)
	_show(sim)
	await tree.process_frame
	_tap_truck(1)
	_check(_control("TruckPanel").visible and "Nobody drives it" in _panel_words(), "a tap chooses a truck")
	_check(_control("DriveTruck").visible and not _control("RepairChosenTruck").visible, "one that is whole can be driven")
	(_control("DriveTruck") as Button).pressed.emit()
	orders.toggle_crew(3)
	await tree.process_frame
	_check(_was_sent(sim, {"type": "take_truck", "crew": 3, "truck": 1}), "Drive asks for the crew: %s" % sim.command)
	orders.toggle_crew(3)
	_tap_truck(2)
	_check(_was_sent(sim, {"type": "repair_truck", "crew": 3, "truck": 2}), "a crew repairs a broken one: %s" % sim.command)
	orders.toggle_crew(3)
	_tap_truck(1)
	_check(_was_sent(sim, {"type": "take_truck", "crew": 3, "truck": 1}), "and drives one that works: %s" % sim.command)


func test_people_sit_in_a_moving_truck() -> void:
	var sim := _truck_run()
	sim.add(1, Vector2i(7000, 9500), 60, 1)
	_show(sim)
	_check(view._crews[1].figure().visible, "the people stand beside it while they work")
	sim.state.crews[0].target_x = 9000
	sim.state.crews[0].x = 7040
	_show(sim)
	_check(not view._crews[1].figure().visible, "and are out of sight on the way")
	_check(_feature().things(sim.snapshot()).is_empty(), "a tap on it means its driver")


func test_truck_faces_the_way_it_goes() -> void:
	var sim := _truck_run()
	sim.add(1, Vector2i(3000, 9500), 60, 1)
	sim.state.crews[0].merge({"x": 3000, "target_x": 9000, "task": "move"}, true)
	_show(sim)
	var shape: TruckShape = _feature()._shapes[1]
	for step in 40:
		sim.state.crews[0].x += 20
		sim.state.trucks.placed[0].x += 20
		_show(sim)
		for part: float in [0.0, 0.4, 0.8]:
			await tree.process_frame
			_sim.frame_passed.emit(part)
			# It has not moved yet in the first frame.
			_check(step + part == 0.0 or absf(angle_difference(shape._heading, PI / 2.0)) < 0.1, "east, at step %d and %s: %s" % [step, part, shape._heading])
	_check(shape.body.position.distance_to(Ground.to_world(3800, 9500)) < 0.5, "and is where its driver is")


func test_loads() -> void:
	var sim := _truck_run()
	sim.load_up(1, 14, 6)
	_show(sim)
	_check("20/30" in _text("Crew1") and "/30" not in _text("Crew2"), "a button says how much its crew carries: " + _text("Crew1"))
	_check(view._crews[1].number.note == "20/30", "and so does the badge")
	sim.state.phase = "warning"
	sim.load_up(1, 14, 6, sim.steps + 250)
	sim.load_up(2, 0, 0, sim.steps + 90)
	_show(sim)
	_check("leave 12 s" in _text("Crew1") and "leave 4 s" in _text("Crew2"), "in a warning, when to leave: " + _text("Crew1"))
	hud.targets.open()
	await tree.process_frame
	_check(_list_has("Carries 14 metal and 6 rare metal, 30 at most.\nMust leave within 12 seconds"), "the list says both")
	hud.targets.close()
	sim.state.crews[0].task = "deliver"
	sim.load_up(2, 0, 0, sim.steps - 1)
	_show(sim)
	_check("20/30" in _text("Crew1"), "one that is on its way needs no telling")
	_check("late" in _text("Crew2"), "one that is too late does: " + _text("Crew2"))
	sim.state.phase = "salvage"
	sim.load_up(2, 0, 0, sim.steps + 90)
	sim.load_up(3, 5, 0, sim.steps + 90)
	_show(sim)
	_check("leave" not in _text("Crew2") and "leave" in _text("Crew3"), "at the end of a run only a load matters")


func test_says_that_metal_must_come_home() -> void:
	var sim := _truck_run()
	sim.load_up(1, 0, 0)
	_sim.advanced.emit(0)
	_check("only once" not in _notice(), "nothing is said as a run begins")
	sim.load_up(1, 1, 0)
	_show(sim)
	_check("only once" in _notice(), "the first load says it: " + _notice())
	hud.notice.hide()
	hud.notice.show_notice("")
	sim.load_up(1, 2, 0)
	_show(sim)
	_check("only once" not in _notice(), "and only the first")
	# In a run where it begins later, loads are there from one step to the next.
	sim = _truck_run()
	_show(sim)
	_event({"type": "carrying_started"})
	sim.load_up(1, 0, 0)
	_show(sim)
	_check("only once" in _notice(), "a run where carrying begins later says it then: " + _notice())


func test_half_empty_truck() -> void:
	var sim := _truck_run()
	sim.add(1, Vector2i(3000, 9500), 60, 1)
	sim.load_up(1, 10, 2)
	sim.state.crews[0].load.most = 90
	sim.state.piles = [{"id": 7, "x": 3600, "y": 9500, "size": 0, "metal": 20, "rare_metal": 0, "heat": 0, "heat_percent": 0,
			"cools_at_step": null, "rare_metal_after_cooling": 0}]
	_show(sim)
	var set_off := {"type": "load_set_off", "crew": 1, "x": 3000, "y": 9500, "metal": 10, "rare_metal": 2, "back_to_pile": null}
	_event(set_off)
	_check("12 of 90" in _notice(), "one that turns back nearly empty says so: " + _notice())
	for other: Dictionary in [{"metal": 60}, {"back_to_pile": 7}, {"crew": 2}]:
		hud.notice.show_notice("")
		_event(set_off.merged(other, true))
		_check("heads home" not in _notice(), "but not with %s" % other)
	hud.notice.show_notice("")
	sim.state.phase = "fall"
	_show(sim)
	_event(set_off)
	_check("heads home" not in _notice(), "nor during a fall, when going further is dangerous")
	sim.state.phase = "calm"
	sim.state.crews[0].load.leave_by_step = sim.steps + 90
	_show(sim)
	_event(set_off)
	_check("heads home" not in _notice(), "nor when it has to be home in time")
	sim.state.crews[0].load.leave_by_step = null
	sim.state.piles[0].x = 14000
	_show(sim)
	_event(set_off)
	_check("heads home" not in _notice(), "nor when home is closer than more metal")


func test_truck_that_fills_up() -> void:
	var sim := _truck_run()
	sim.add(1, Vector2i(3000, 9500), 60, 1)
	sim.load_up(1, 10, 2)
	sim.state.trucks["fill_up"] = true
	sim.state.piles = [{"id": 7, "x": 3600, "y": 9500, "size": 0, "metal": 20, "rare_metal": 4, "heat": 0, "heat_percent": 0,
			"cools_at_step": null, "rare_metal_after_cooling": 4}]
	var crew: Dictionary = sim.state.crews[0]
	crew.load.most = 90
	_show(sim)
	var goes_on := {"type": "load_goes_on", "crew": 1, "x": 3000, "y": 9500, "metal": 10, "rare_metal": 2, "to_pile": 7}
	crew.load.most = 30
	_show(sim)
	_event(goes_on)
	_event({"type": "crew_finished", "crew": 2, "reason": "pile_empty"})
	crew.load.most = 90
	_show(sim)
	await tree.process_frame
	_check("room for 78 more" in _notice(), "the first time says why, with the room of the truck it has just got in: " + _notice())
	_check("has gathered everything" in _notice(), "and takes no other message away: " + _notice())
	hud.notice.show_notice("")
	_event(goes_on)
	await tree.process_frame
	_check("goes on" not in _notice(), "and only the first")
	crew.merge({"task": "gather", "x": 3000, "y": 9500, "target_x": 3600, "target_y": 9500}, true)
	crew.load["fills_up_at"] = 7
	crew.load.leave_by_step = sim.steps + 90
	_show(sim)
	_check("next: 24" in _text("Crew1"), "its button says where it goes next: " + _text("Crew1"))
	_check("20 metal and 4 rare" in _feature_of("LoadsFeature").words_for_crew(1), "the list tells the kinds apart")
	_check("leave" not in _text("Crew1"), "and not when to leave, because it does so by itself")
	crew.x = 3600
	_show(sim)
	_check("12/90" in _text("Crew1"), "there, it shows the load again: " + _text("Crew1"))
	crew.load.erase("fills_up_at")
	crew.load.leave_by_step = null
	_show(sim)
	_event({"type": "load_set_off", "crew": 1, "x": 3000, "y": 9500, "metal": 10, "rare_metal": 2, "back_to_pile": null})
	_check("heads home" not in _notice(), "nobody asks for what the truck does by itself: " + _notice())


func test_warns_of_a_truck_outside_a_shield() -> void:
	var sim := _truck_run()
	var at := Vector2i(3000, 9500)
	sim.add(1, at, 60)
	sim.state.shields = []
	sim.state.phase = "warning"
	sim.state.zones = [{"zone": 1, "x": at.x + 900, "y": at.y, "radius": 500, "likely_size": 1, "blast_radius": 500}]
	var step := func() -> void:
		_event({"type": "phase_started", "phase": "warning", "fall": 1, "ends_at_step": 999})
		hud.notice.show_notice("")
		_show(sim)
		await tree.process_frame
	await step.call()
	_check("Truck 1 stands outside a working shield" in _notice(), "one that could be hit is told: " + _notice())
	_check("Truck not covered" in _feature()._shapes[1].label.text and _feature()._shapes[1]._danger.visible, "and marked on the map")
	hud.notice.show_notice("")
	_show(sim)
	await tree.process_frame
	_check("outside" not in _notice(), "once in a warning")
	_check(_feature().things(_sim.snapshot())[0].text.contains("slag could hit it"), "the list of the map says it too")
	sim.add(2, at + Vector2i(200, 0), 60)
	await step.call()
	_check("Truck 1" in _notice() and "Truck 2" in _notice(), "two are told together: " + _notice())
	sim.state.trucks.placed.pop_back()
	var shield := {"id": 1, "x": at.x, "y": at.y, "health": 100, "max_health": 100, "radius": 800, "ready_at_step": 0}
	for safe: String in ["far", "broken", "driven away", "covered"]:
		var truck: Dictionary = sim.state.trucks.placed[0]
		sim.state.zones[0].x = at.x + (1100 if safe == "far" else 900)
		truck.health = 0 if safe == "broken" else 60
		truck.driver = 1 if safe == "driven away" else null
		sim.state.crews[0].merge({"x": at.x, "y": at.y, "target_x": 0 if safe == "driven away" else at.x, "target_y": at.y}, true)
		sim.state.shields = [shield] if safe == "covered" else []
		await step.call()
		_check("outside" not in _notice() and not _feature()._shapes[1]._danger.visible, "nothing is said of one that is " + safe)
	shield.health = 0
	await step.call()
	_check("outside" in _notice(), "a broken shield covers nothing")
	shield.merge({"health": 100, "ready_at_step": sim.steps + 50}, true)
	sim.phase_ends = sim.steps + 90
	await step.call()
	_check("outside" not in _notice(), "one that is ready before the fall does")
	sim.phase_ends = sim.steps + 30
	await step.call()
	_check("outside" in _notice(), "and one that is not, does not")
	sim.state.trucks.placed[0].driver = 1
	sim.state.crews[0].merge({"x": at.x, "y": at.y, "target_x": at.x, "target_y": at.y}, true)
	_event({"type": "phase_started", "phase": "warning", "fall": 1, "ends_at_step": 999})
	hud.notice.show_notice("No shield")
	_show(sim)
	await tree.process_frame
	_check(_notice().begins_with("No shield\n") and "Truck 1" in _notice(), "one whose driver works is told too, below other messages: " + _notice())
	_check(_feature()._shapes[1]._danger.visible, "and marked")
	sim.state.outcome = "lost"
	_show(sim)
	_check(not _feature()._shapes[1]._danger.visible, "the mark goes as the run ends")


func test_truck_without_driver_leaves_its_load_in_reach() -> void:
	var sim := _truck_run()
	sim.add(1, Vector2i(5000, 11000), 0)
	sim.state.piles = [{"id": 7, "x": 5000, "y": 11000, "size": 0, "metal": 20, "rare_metal": 0, "heat": 0, "heat_percent": 0,
			"cools_at_step": null, "rare_metal_after_cooling": 0}]
	_show(sim)
	_tap_truck(1)
	_check(_control("TruckPanel").visible, "a tap on the truck chooses it")
	orders.clear()
	_tap_ground(5000, 11000)
	_check(not _control("TruckPanel").visible, "a tap on the pile does not")


func test_events_are_told() -> void:
	var sim := _truck_run()
	sim.add(1, Vector2i(7000, 9500), 0)
	sim.load_up(1, 14, 6)
	_show(sim)
	for told: Array in [["idle", null, "waits for an order"], ["gather", 3, "goes back to its metal"], ["shelter", null, "now drives Truck 1."]]:
		sim.state.crews[1].task = told[0]
		_event({"type": "truck_taken", "truck": 1, "crew": 2, "x": 7000, "y": 9500, "back_to_pile": told[1]})
		_event({"type": "crew_finished", "crew": 3, "reason": "truck_taken"})
		_show(sim)
		await tree.process_frame
		_check(tr("screen.crew.finished.truck_taken").format({"crew": sim.state.crews[2].name}) in _notice(), "why another crew stopped stays: " + _notice())
		_check("now drives Truck 1" in _notice() and told[2] in _notice(), "a crew that takes one says what it does then: " + _notice())
	_event({"type": "truck_damaged", "truck": 1, "x": 7000, "y": 9500, "zone": 1, "size": 2, "damage": 60, "health": 0, "cover": "none", "shield": null})
	_check("Truck 1 is broken" in _notice(), "a broken truck is told")
	for event: Dictionary in [{"type": "load_delivered", "crew": 1, "metal": 14, "rare_metal": 6, "back_to_pile": null},
			{"type": "load_dropped", "crew": 1, "metal": 3, "rare_metal": 0, "pile": 9},
			{"type": "load_set_off", "crew": 1, "metal": 3, "rare_metal": 0, "back_to_pile": null}]:
		_event(event.merged({"x": 7000, "y": 9500}))
	var said := view._rising.filter(func(words: Variant) -> bool: return is_instance_valid(words)).map(
			func(words: MapLabel) -> String: return words.text)
	for words: String in ["Truck -60", "+14 metal, +◆6 rare", "Left here: 3", "Going home"]:
		_check(words in said, "the map says %s: %s" % [words, said])
	_event({"type": "phase_started", "phase": "salvage", "fall": 1, "ends_at_step": 999})
	_check("1 loss" in _text("ReportTitle"), "the title counts it: " + _text("ReportTitle"))
	_check("Slag broke: Truck 1." in _text("ReportText"), "the report names the truck: " + _text("ReportText"))
	_event({"type": "load_too_late", "crew": 1, "x": 0, "y": 0, "metal": 14, "rare_metal": 6})
	_event({"type": "run_ended", "outcome": "survived", "fall": 1, "rare_metal": 5, "rare_metal_gathered": 5})
	_check("lost: 14 metal and 6 rare metal" in _text("ReportText"), "and the last one what came too late: " + _text("ReportText"))


func test_words_for_every_reason() -> void:
	for key: String in ["screen.refused.no_such_truck", "screen.refused.truck_taken", "screen.refused.truck_broken",
			"screen.refused.not_driving", "screen.crew.finished.truck_taken", "screen.crew.finished.truck_broken",
			"screen.crew.task.take_truck", "screen.crew.task.repair_truck", "screen.crew.task.deliver",
			"accessibility.crew.take_truck", "accessibility.crew.repair_truck", "accessibility.crew.deliver"]:
		_check(tr(key) != key, key + " has words")


## Whole words, with the number of the crew, also in large text.
func test_notes_fit_on_buttons() -> void:
	var sim := _truck_run()
	sim.add(1, Vector2i(7000, 9500), 60, 1)
	sim.load_up(1, 10, 2, sim.steps + 900)
	sim.state.piles = [{"id": 7, "x": 3600, "y": 9500, "size": 0, "metal": 140, "rare_metal": 4, "heat": 0, "heat_percent": 0,
			"cools_at_step": null, "rare_metal_after_cooling": 4}]
	sim.state.crews[0].merge({"task": "gather", "x": 7000, "y": 9500, "target_x": 3600, "target_y": 9500}, true)
	sim.state.crews[0].load["fills_up_at"] = 7
	for factor: float in [1.0, 1.5, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			tree.root.size = size
			_show(sim)
			for frame in 4:
				await tree.process_frame
			_show(sim)
			var button := _control("Crew1") as CrewButton
			_check("144" in button.words and button.words.begins_with("1"), "it says how much and who at %s, %s: %s" % [size, factor, button.words])
			_check(button.width_for(button.words) <= button.size.x + 1.0, "%s fits at %s, %s" % [button.words.c_escape(), size, factor])
			_check(button._first.get_theme_font(&"font").has_char("→".unicode_at(0)), "the font has the arrow")
	TextSize.apply(tree, 1.0)


## The seconds are what counts, so they are never cut off, and two crews never look the same.
func test_seconds_to_leave_fit_on_buttons() -> void:
	var sim := _truck_run()
	for factor: float in [1.0, 1.5, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			tree.root.size = size
			for phase: String in ["calm", "warning"]:
				sim.state.phase = phase
				sim.load_up(1, 0, 0, sim.steps + 20 * 60 + 10)
				sim.load_up(2, 0, 0, sim.steps + 20 * 15 + 10)
				_show(sim)
				for frame in 4:
					await tree.process_frame
				# The clock goes on meanwhile.
				sim.load_up(1, 0, 0, sim.steps + 20 * 60 + 10)
				sim.load_up(2, 0, 0, sim.steps + 20 * 15 + 10)
				_show(sim)
				for crew in 2:
					var button := _control("Crew%d" % (crew + 1)) as CrewButton
					var said := " at %s, %s, %s: %s" % [size, factor, phase, button.words.c_escape()]
					_check("%d s" % [60, 15][crew] in button.words and button.words.begins_with(str(crew + 1)), "who and how long" + said)
					_check(button.width_for(button.words) <= button.size.x + 1.0, "it has room" + said)
	TextSize.apply(tree, 1.0)


func test_fits_on_phones() -> void:
	var sim := _truck_run()
	sim.add(1, Vector2i(7000, 9500), 30, 1)
	sim.add(2, Vector2i(5000, 11000), 30)
	sim.load_up(1, 14, 6)
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			tree.root.size = size
			_show(sim)
			for shown: String in ["offer", "truck", "driver"]:
				orders.clear()
				if shown == "offer":
					orders.place_with(_feature(), "")
				elif shown == "truck":
					orders.choose_thing(_feature(), 2, "")
				else:
					orders.toggle_crew(1)
				for frame in 4:
					await tree.process_frame
				var part := _control({"offer": "BuyTruck", "truck": "DriveTruck", "driver": "RideTruck"}[shown])
				var rect := part.get_global_rect()
				_check(rect.size.x >= 48 and rect.size.y >= 48, "%s at %s, %s: finger sized" % [part.name, size, factor])
				_check(rect.position.x >= 0 and rect.end.x <= tree.root.get_visible_rect().size.x,
						"%s at %s, %s: on screen" % [part.name, size, factor])
	TextSize.apply(tree, 1.0)


func _truck_run() -> TruckSim:
	_sim.make_sim = func() -> Object: return TruckSim.new()
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	return _sim._sim


func _show(sim: FakeSim) -> void:
	sim.steps += 1
	_sim.advanced.emit(sim.steps)


func _event(event: Dictionary) -> void:
	_sim.event_received.emit(event.merged({"step": 1}))


func _feature() -> TrucksFeature:
	return _feature_of("TrucksFeature")


func _feature_of(kind: String) -> RegionFeature:
	return screen.find_children("*", kind, true, false)[0]


func _tap_ground(x: int, y: int) -> void:
	orders.tap(Ground.to_world(x, y), _camera.unproject_position)


## Where it is drawn, which is beside its place.
func _tap_truck(id: int) -> void:
	var seen: Vector2i = _feature()._shapes[id].seen_at()
	_tap_ground(seen.x, seen.y)


func _panel_words() -> String:
	return (_control("TruckPanel").find_child("PlacingWords", true, false) as Label).text


func _was_sent(sim: FakeSim, order: Dictionary) -> bool:
	return sim.command.merged(order, true) == sim.command


func _wait_out() -> void:
	# The same clock as the button's, because a timer can run ahead of it after a slow frame.
	var until := Time.get_ticks_msec() + TrucksFeature.TOO_SOON + 100
	while Time.get_ticks_msec() < until:
		await tree.process_frame


func _notice() -> String:
	return hud.notice.find_children("*", "Label", true, false).reduce(
			func(all: String, label: Label) -> String: return all + label.text, "")


func _list_has(words: String) -> bool:
	return hud.targets.find_children("*", "Button", true, false).any(
			func(row: Button) -> bool: return words in row.text)
