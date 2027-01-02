extends "screen_test.gd"
## Hints for new players: when each comes, when it stops for good, and that they can be off.

const GUN := "Kind_ground_gun"

var _fake: FakeSim
var _hints: Hints


func open_game() -> void:
	await super()
	Lessons.forget_all()


## As the game ships.
func test_on() -> void:
	_check(Hints.enabled, "hints are switched on")
	_main.open_settings()
	_check(_main.settings.find_child("ShowHints", true, false) != null, "the settings offer them")
	_main._close_settings()


func test_off() -> void:
	Hints.enabled = false
	_open_region()
	_new_paused_run()
	await _wait(6.0)
	_check(not _control("HintPanel").visible and orders.chosen_crew() == 0, "nothing helps while hints are off")
	_sim.send({"type": "move_crew", "crew": 1, "x": 0, "y": 0})
	_check(not Lessons.ALL.any(Lessons.knows), "and nothing is remembered")
	_main.open_settings()
	_check(_main.settings.find_child("ShowHints", true, false) == null, "the settings do not offer them")
	_main._close_settings()
	Hints.enabled = true
	_open_region()


func test_first_order() -> void:
	_begin_run(false)
	# Otherwise the next hint would be about mending it.
	_fake.state.shields[0].health = 100
	await tree.process_frame
	_check(orders.chosen_crew() == 1, "the first crew is chosen for a new player")
	_check(_hints._mark.visible, "the metal is pointed out at once")
	_check(_words() == "", "words wait")
	await _wait(5.1)
	_check(_words() == "Tap the glowing metal.", "a stuck player gets words: " + _words())
	orders.clear()
	await tree.process_frame
	_check(_words() == "Choose a crew, then tap the glowing metal.", "and others when no crew is chosen: " + _words())
	_say_event("crew_ordered", {"crew": 1, "task": "gather", "x": 1, "y": 1})
	await tree.process_frame
	_check(_words() == "" and not _hints._mark.visible, "the hint goes when it is done")
	_check(Lessons.knows("gather") and not Lessons.knows("hot_slag"), "the lesson is learned")
	# Makes it read the file again.
	Settings.path = Settings.path
	_begin_run(false)
	await _wait(6.0)
	_check(_words() == "" and orders.chosen_crew() == 0, "it never comes back, also after a restart")


func test_points_at_what_can_be_tapped() -> void:
	Lessons.forget_all()
	_begin_run(true)
	_look()
	await _wait(1.0)
	var under := _camera.project_ray_origin(_centre("Pause"))
	var way := _camera.project_ray_normal(_centre("Pause"))
	var at := Ground.to_units(under - way * under.y / way.y)
	_fake.state.piles.append(_fake.state.piles[0].merged({"id": 5, "x": at.x, "y": at.y}, true))
	_fake.state.pad.merge({"x": at.x, "y": at.y}, true)
	await _wait(1.0)
	_check(_hints._mark.position.is_equal_approx(Ground.to_world(6000, 6000)), "metal under a button is passed over")
	_fake.state.piles.pop_front()
	await _wait(1.0)
	_check(_hints._mark.position.is_equal_approx(Ground.to_world(at.x, at.y)), "but still marked when there is no other")
	_advance(5.1)
	await _wait(1.0)
	_check(_words() == "Drag the map to find the glowing metal.", "with words that help to find it: " + _words())


func test_words_wait_in_a_pause() -> void:
	Lessons.forget_all()
	_begin_run(true)
	_look()
	await _wait(6.0)
	_check(_words() == "", "words do not come while the player has paused")
	_advance(5.1)
	await tree.process_frame
	_check(_words() != "", "they come as the game goes on")
	await _wait(6.0)
	_check(_words() != "", "and stay in a pause")
	(_control("More") as Button).button_pressed = true
	await tree.process_frame
	_check(_words() == "", "More hides them, because it hides the orders")
	(_control("More") as Button).button_pressed = false
	Settings.write(Hints.SECTION, Hints.SHOW, false)
	_look()
	await tree.process_frame
	_check(_words() == "" and not _hints._mark.visible, "a player can turn hints off")
	Settings.clear(Hints.SECTION)


func test_first_warning() -> void:
	_begin_run(true)
	_fake.state.phase = "warning"
	_look()
	await tree.process_frame
	_advance(4.0)
	await tree.process_frame
	_check(_words() == "", "five seconds to find out alone")
	_check(_hints._mark.visible and _hints._mark.position.is_equal_approx(Ground.to_world(8192, 8192)), "the pad is pointed out")
	_advance(1.1)
	await tree.process_frame
	var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://data/crews.json"))
	var why := " Its shelter keeps slag off. Crews heal there, %d health a second." % rules.heal_per_second
	_check(_words() == "Choose Flint, then tap the outpost." + why, "words for a crew outside: " + _words())
	orders.toggle_crew(2)
	await tree.process_frame
	_check(_words() == "Tap the outpost to bring Ember home." + why, "the chosen crew is named: " + _words())
	# One is under a working shield, one is on its way home, and one is down.
	_fake.state.crews[0].merge({"x": 8192, "y": 6000}, true)
	_fake.state.crews[1].task = "shelter"
	_fake.state.crews[2].health = 0
	_look()
	await tree.process_frame
	_check(_words() == "" and not _hints._mark.visible, "nobody is left to bring home")
	_fake.state.shields[0].health = 0
	_look()
	await tree.process_frame
	_advance(11.0)
	await tree.process_frame
	_check(_words() != "", "a broken shield covers nobody")
	_fake.state.fall = 2
	_look()
	_advance(11.0)
	await tree.process_frame
	_check(_words() == "", "later warnings give no advice")


func test_hot_slag() -> void:
	_begin_run(true)
	_fake.state.phase = "salvage"
	_look()
	await tree.process_frame
	_check(_hints._mark.position.is_equal_approx(Ground.to_world(6000, 6000)), "white slag is pointed out")
	_advance(5.1)
	await tree.process_frame
	_check(_words() == "White slag scores most. Send a crew.", "with words: " + _words())
	_fake.state.piles[0].heat = 2
	_look()
	await tree.process_frame
	_check(_words() == "" and not _hints._mark.visible, "not once it has cooled")
	_say_event("crew_ordered", {"crew": 1, "task": "gather", "x": 6000, "y": 6000})
	_check(Lessons.knows("hot_slag") and Lessons.knows("gather"), "gathering hot slag teaches both")


func test_repair() -> void:
	Lessons.learn("gather")
	_begin_run(true)
	_fake.state.fall = 2
	_look()
	await tree.process_frame
	_check(_hints._mark.position.is_equal_approx(Ground.to_world(8192, 6000)), "the damaged shield is pointed out")
	_advance(20.1)
	await tree.process_frame
	_check(_words() == "Choose a crew, then press Repair shield.", "words: " + _words())
	orders.toggle_crew(1)
	await tree.process_frame
	_check(_words() == "Press Repair shield.", "with a crew chosen: " + _words())
	_check(_glows("RepairShield") and not _hints._mark.visible,
			"the button is pointed out, because a tap on a shield at the pad shelters the crew")
	(hud.orders.get_node("%RepairShield") as Button).pressed.emit()
	_check(_fake.command.get("type") == "repair_shield",
			"and pressing it orders the repair")
	_fake.state.metal = 0
	_look()
	await tree.process_frame
	_check(_words() == "" and not _hints._mark.visible, "not without metal")
	_say_event("crew_ordered", {"crew": 1, "task": "repair_shield", "x": 1, "y": 1})
	_check(Lessons.knows("repair"), "one repair is enough")
	_fake.state.metal = 10
	_look()
	await tree.process_frame
	_check(not _glows("RepairShield"), "and the button stops glowing")


func test_moving_a_shield() -> void:
	_begin_run(true)
	_fake.state.merge({"phase": "warning", "fall": 3}, true)
	_look()
	await tree.process_frame
	_check(not _hints._mark.visible, "not before the fourth fall")
	_fake.state.fall = 4
	_look()
	await tree.process_frame
	_check(_hints._mark.position.is_equal_approx(Ground.to_world(8192, 6000)), "a working shield is pointed out")
	_advance(10.1)
	await tree.process_frame
	_check(_words() == "Tap a shield, then tap where it goes.", "with words: " + _words())
	_fake.state.crews[0].merge({"task": "idle", "x": 1000, "y": 1000}, true)
	orders.toggle_crew(1)
	await tree.process_frame
	_check(_words() == "" and not _hints._mark.visible, "not while the chosen crew is out in the open")
	_fake.state.crews[0].task = "shelter"
	_look()
	await tree.process_frame
	_check(_glows("Crew1") and not _hints._mark.visible, "with a crew chosen, a tap on the shield would order a repair")
	_advance(3.1)
	await tree.process_frame
	_check(_words() == "Press Flint again, then tap a shield.", "so the player lets go first: " + _words())
	(_control("Crew1") as Button).pressed.emit()
	await tree.process_frame
	_check(orders.chosen_crew() == 0 and not _glows("Crew1"), "then it stops")
	_check(_words() == "Tap a shield, then tap where it goes." and _hints._mark.visible, "and the shield is next: " + _words())
	var crews: Array = _fake.state.crews
	for crew: Dictionary in crews:
		crew.health = 0
	await tree.process_frame
	_check(_hints._mark.visible, "also when every crew is down")
	_fake.state.shields[0].health = 0
	_look()
	await tree.process_frame
	_check(not _hints._mark.visible, "a broken shield is not worth moving")
	_fake.state.shields[0].health = 90
	_look()
	await tree.process_frame
	# The stand-in's phases always have the same time left.
	var state := _fake.snapshot()
	for left: Array in [[20.5, true], [19.5, false]]:
		state.phase_ends_at_step = state.step + int(left[0] * 20)
		var hint := HintRules.lesson(state, 0, func(_pile: Dictionary) -> bool: return true, 20)
		_check(hint.is_empty() != left[1], "%s seconds before the slag" % left[0])
	_say_event("shield_placed", {"shield": 1, "x": 8192, "y": 6000, "ready_at_step": 0})
	_check(not Lessons.knows("move_shield"), "an order to stay is not a move")
	_say_event("shield_placed", {"shield": 1, "x": 9000, "y": 6000, "ready_at_step": 0})
	await tree.process_frame
	_check(Lessons.knows("move_shield") and not Lessons.knows("new_shield"), "one move is enough")
	_check(not _hints._mark.visible, "and the hint goes")
	Lessons.forget_all()


func test_beacon() -> void:
	Lessons.forget_all()
	_begin_run(true)
	_fake.state.merge({"phase": "warning", "fall": 3, "metal": 60}, true)
	_look()
	await tree.process_frame
	_advance(5.1)
	await tree.process_frame
	_check(_words() == "", "nothing while the beacon is off")
	var beacon := {"metal_cost": 40, "reach": 1500, "hold": 5, "standing": null}
	_fake.state["beacon"] = beacon
	for state: Array in [[2, "warning", 60, false], [3, "calm", 60, false], [3, "warning", 39, false], [3, "warning", 40, true]]:
		_fake.state.merge({"fall": state[0], "phase": state[1], "metal": state[2]}, true)
		_look()
		await tree.process_frame
		_check(_glows("Build") == state[3], "the button in fall %d, %s, with %d metal" % state.slice(0, 3))
	_check(_words() == "", "words wait")
	_advance(5.1)
	await tree.process_frame
	_check(_words() == "Press Beacon, then choose a place.", "and come: " + _words())
	_check(not _hints._mark.visible, "no place is pointed out")
	orders.toggle_crew(1)
	await tree.process_frame
	_check(_glows("Build"), "also with a crew chosen")
	(_control("Beacon") as Button).pressed.emit()
	await tree.process_frame
	_check(orders.choice == Orders.Choice.PLACE and _words() == "" and not _glows("Build"),
			"the beacon's own panel takes over")
	orders.clear()
	await tree.process_frame
	_check(_glows("Build"), "it comes back for a player who stops")
	_fake.state["beacon"] = beacon.merged({"standing": {"x": 9000, "y": 9000, "takes": [], "size": 0,
			"blast_radius": 0, "largest_size": 0, "largest_blast_radius": 0, "would_hurt_pad": false}}, true)
	_look()
	await tree.process_frame
	_check(not _glows("Build"), "not while one stands")
	_say_event("beacon_placed", {"x": 9000, "y": 9000, "metal_paid": 40})
	_check(Lessons.knows("beacon"), "one is enough")
	Lessons.forget_all()


func test_build_a_gun() -> void:
	_begin_wave_run()
	_fake.state.merge({"fall": 2, "metal": 60}, true)
	_fake.state.waves.coming = _wave(3, "through_the_fall")
	_look()
	await tree.process_frame
	_check(not _glows("Build"), "not for a wave that comes with a fall")
	_fake.state.waves.coming = _wave(3, "in_calm")
	_look()
	await tree.process_frame
	_check(_glows("Build") and _words() == "", "the button glows first, before a damaged shield is pointed out")
	_advance(5.1)
	await tree.process_frame
	_check(_words() == "Machines come in the next calm. Build a gun near their path.", "then words: " + _words())
	orders.toggle_crew(1)
	_fake.state.metal = 50
	_look()
	await tree.process_frame
	_check(not _glows("Build") and _words() != "", "without the metal only the words, also with a crew chosen")
	await _wait(20.0)
	_check(not Lessons.knows("build_gun"), "a pause does not count as reading")
	_sim.paused = false
	_hints._count_reading(14.0)
	_check(not Lessons.knows("build_gun"), "there is time to read")
	_hints._count_reading(1.1)
	_sim.paused = true
	_look()
	await tree.process_frame
	_check(Lessons.knows("build_gun") and _words() == "", "once is enough, and the repair hint waits its turn")
	_advance(20.1)
	await tree.process_frame
	_check("Repair shield" in _words(), "then it comes: " + _words())
	Lessons.forget_all()
	_say_event("building_placed", {"building": 1, "kind": "shed", "x": 1, "y": 1, "ready_at_step": 0})
	_check(not Lessons.knows("build_gun"), "another building is no gun")
	_say_event("building_placed", {"building": 2, "kind": "ground_gun", "x": 1, "y": 1, "ready_at_step": 0})
	_check(Lessons.knows("build_gun"), "building one teaches it")
	Lessons.forget_all()


func test_meet_the_machines() -> void:
	_begin_wave_run()
	_fake.state.merge({"fall": 3, "metal": 0}, true)
	_fake.state.waves.here = _wave(3, "in_calm")
	var crew: Dictionary = _fake.state.crews[0]
	for other: Dictionary in _fake.state.crews:
		other.merge({"task": "shelter", "x": 8192, "y": 8192, "target_x": 8192, "target_y": 8192}, true)
	_look()
	await tree.process_frame
	_advance(2.1)
	await tree.process_frame
	_check(_words() == "Send crews to meet the machines, or the outpost takes the damage.", "nobody will stop them: " + _words())
	var gun := {"id": 1, "kind": "ground_gun", "x": 4000, "y": 9000, "width": 2, "depth": 2, "health": 40, "max_health": 40,
			"ready_at_step": 0, "setup_steps_left": 0, "carried_by": null, "target": null}
	# What a crew does, where it is going, what is different about the gun, and whether the path is defended.
	for case: Array in [
			["idle", Vector2i(8192, 8192), null, false], ["move", Vector2i(4000, 8400), null, true],
			["idle", Vector2i(4000, 8700), null, false], ["gather", Vector2i(4000, 8400), null, false],
			["set_up_building", Vector2i(4000, 9000), {"setup_steps_left": 9}, true],
			["shelter", Vector2i(8192, 8192), {}, true], ["shelter", Vector2i(8192, 8192), {"setup_steps_left": 9}, false],
			["shelter", Vector2i(8192, 8192), {"health": 0}, false], ["shelter", Vector2i(8192, 8192), {"y": 11000}, false],
			["shelter", Vector2i(8192, 8192), {"y": 11000, "reach": 2826}, true]]:
		crew.merge({"task": case[0], "target_x": case[1].x, "target_y": case[1].y}, true)
		_fake.state.buildings.placed = [] if case[2] == null else [gun.merged(case[2], true)]
		_check((HintRules._meet_machines(_fake.snapshot()).is_empty()) == case[3], "defended or not: %s" % [case])
	_fake.state.buildings.placed = []
	crew.task = "shelter"
	for at_pad: bool in [false, true]:
		_fake.state.waves.enemies = [{"id": 1, "kind": "marcher", "x": 4000, "y": 8192, "at_pad": at_pad,
				"at_wall": null, "health": 100, "max_health": 100}]
		_check(HintRules._meet_machines(_fake.snapshot()).is_empty() == at_pad, "until one is at the outpost: %s" % at_pad)
	_fake.state.waves.enemies = []
	for phase: String in ["warning", "fall"]:
		_fake.state.phase = phase
		_look()
		await tree.process_frame
		_check(_hints._hint.get("lesson") != "meet_machines", "nobody is called out in a " + phase)
	_say_event("enemy_hurt", {"enemy": 1, "crew": null, "zone": 1, "building": null, "health": 1, "x": 1, "y": 1, "damage": 1})
	_check(not Lessons.knows("meet_machines"), "slag teaches nothing")
	_say_event("enemy_hurt", {"enemy": 1, "crew": 1, "zone": null, "building": null, "health": 1, "x": 1, "y": 1, "damage": 1})
	_check(Lessons.knows("meet_machines"), "a fight does")
	Lessons.forget_all()


func test_send_the_rigs() -> void:
	_begin_wave_run()
	_fake.state.merge({"fall": 3, "metal": 0}, true)
	_fake.state.waves.here = _wave(3, "in_calm")
	for crew: Dictionary in _fake.state.crews:
		crew.merge({"task": "shelter", "x": 8192, "y": 8192, "target_x": 8192, "target_y": 8192}, true)
	_look()
	await tree.process_frame
	_check(_hints._hint.get("lesson") == "meet_machines", "crews are all there is without rigs")
	var rig := {"id": 1, "x": 8192, "y": 8900, "health": 150, "home": null, "sheltered": false, "enemy": null,
			"post_x": 8192, "post_y": 8900, "target_x": 8192, "target_y": 8900}
	_fake.state["fighters"] = {"metal_cost": 90, "ready_seconds": 10, "most": 6, "ready_at_steps": [], "max_health": 150, "reach": 512,
			"damage_per_second": 15, "wreck_metal": 30, "all": [rig]}
	_look()
	await tree.process_frame
	_check(_glows("Rigs") and _words() == "", "the button glows first")
	_advance(2.1)
	await tree.process_frame
	_check(_words() == "Press Rigs, then tap the machines' path. Rigs shoot machines in reach by themselves.", "then words: " + _words())
	(_control("Rigs") as Button).pressed.emit()
	await tree.process_frame
	await tree.process_frame
	_check(orders.placing is RigsFeature and _words() == "Tap the machines' path. Rigs shoot machines in reach by themselves." and not _glows("Rigs"), "the only rig is chosen at once: " + _words())
	_fake.state.fighters.all.append(rig.merged({"id": 2, "x": 8600, "target_x": 8600, "post_x": 8600}, true))
	orders.clear()
	hud.orders.rigs.open(true)
	_look()
	await tree.process_frame
	await tree.process_frame
	_check(_words() == "Choose a rig, then tap the machines' path. Rigs shoot machines in reach by themselves." and _glows("AllRigs"), "one of several has to be chosen: " + _words())
	_fake.state.waves.enemies = [{"id": 1, "kind": "marcher", "x": 8000, "y": 8192, "at_pad": true, "health": 100, "max_health": 100}]
	_look()
	await tree.process_frame
	_check(_hints._hint.is_empty(), "at the outpost they shoot without an order")
	_fake.state.waves.enemies = []
	_say_event("fighter_ordered", {"fighter": 1, "x": 5000, "y": 8192})
	_look()
	await tree.process_frame
	_check(Lessons.knows("send_rigs") and _hints._hint.get("lesson") == "meet_machines", "a rig was sent, but only to the outpost")
	rig.merge({"target_x": 5000, "target_y": 8192}, true)
	_look()
	await tree.process_frame
	_check(_hints._hint.is_empty(), "a rig on their path defends it")
	Lessons.forget_all()


func test_machines_march() -> void:
	_begin_wave_run()
	_fake.state.merge({"fall": 5, "phase": "warning"}, true)
	_fake.state.waves.here = _wave(5, "in_calm")
	_look()
	await tree.process_frame
	_advance(2.1)
	await tree.process_frame
	_check(_words() == "", "a wave that came in calm is no news")
	_fake.state.waves.here = _wave(5, "through_the_fall")
	_look()
	await tree.process_frame
	_advance(2.1)
	await tree.process_frame
	_check(_words() == "Machines march during this fall. Crews in the shelter don't fight.", "a fact, and no advice: " + _words())
	_check(tr("waves.sheltered_dont_fight") in _words(), "in the words of the message about waves")
	_check(not _hints._mark.visible, "nothing is pointed out")
	_sim.paused = false
	_hints._count_reading(Hints.READ_TIME)
	_sim.paused = true
	_look()
	await tree.process_frame
	_check(_words() == "" and Lessons.knows("march"), "once")
	Lessons.forget_all()


func test_supply_line() -> void:
	_begin_wave_run()
	Lessons.learn("repair")
	_fake.state.merge({"fall": 4, "metal": 80}, true)
	_look()
	await tree.process_frame
	_check(_hints._hint.is_empty(), "nothing while chains are off")
	var kind := {"width": 2, "depth": 2, "price": {"metal": 40, "rare_metal": 0}, "build_seconds": 5, "max_health": 60,
			"damage_per_size": 20}
	_fake.state.buildings.kinds.append_array([kind.merged({"kind": "sulphur_drill", "makes": "sulphur", "on_deposit": true}),
			kind.merged({"kind": "powder_workshop", "makes": "powder"})])
	var deposit := {"id": 1, "goods": "sulphur", "x": 6000, "y": 6000, "left": 120, "held": 120, "building": null}
	var chains := {"deposits": [deposit], "works": [], "belts": [], "pad": [{"goods": "powder", "count": 0, "holds": 20}]}
	_fake.state["chains"] = chains
	_look()
	await tree.process_frame
	_check(_hints._mark.visible and _hints._mark.position.is_equal_approx(Ground.to_world(6000, 6000)), "the deposit is pointed out")
	_check(_glows("Build") or _glows("Kind_sulphur_drill"), "and the way to the drill")
	_advance(5.1)
	await tree.process_frame
	_check(_words() == "A drill here digs sulphur. A workshop makes powder from it.", "with words: " + _words())
	var seen := func(_thing: Dictionary) -> bool: return true
	var state := _fake.snapshot()
	_check(HintRules._drill(state.merged({"metal": 79}, true), seen).is_empty(), "not without metal for both")
	_check(HintRules._drill(state, func(_thing: Dictionary) -> bool: return false).words == "hints.drill.find",
			"other words while the deposit is off the screen")
	deposit.building = 9
	_check(HintRules._drill(state, seen).is_empty(), "nor for a deposit with a drill on it")
	deposit.building = null
	_fake.state.waves.here = _wave(4, "in_calm")
	_check(HintRules._drill(_fake.snapshot(), seen).is_empty(), "nor while machines are here")
	_fake.state.waves.merge({"here": null, "coming": _wave(5, "in_calm")}, true)
	_check(HintRules._drill(_fake.snapshot(), seen).is_empty(), "nor right before they come")
	_fake.state.waves.coming = _wave(5, "through_the_fall")
	_check(not HintRules._drill(_fake.snapshot(), seen).is_empty(), "but before a fall that they march through")
	var gun := {"id": 9, "kind": "ground_gun", "x": 4000, "y": 9000, "width": 2, "depth": 2, "health": 40, "max_health": 40,
			"ready_at_step": 0, "setup_steps_left": 0, "carried_by": null, "target": null}
	# The fall, the next wave, what is different about the gun, and whether a drill is suggested.
	for case: Array in [[1, null, null, false], [1, null, {}, true], [1, null, {"setup_steps_left": 9}, false],
			[1, null, {"health": 0}, false], [1, null, {"carried_by": 1}, false], [2, _wave(3, "in_calm"), {}, false],
			[3, _wave(3, "through_the_fall"), null, false], [3, null, null, true],
			[3, _wave(5, "through_the_fall"), null, true]]:
		_fake.state.fall = case[0]
		_fake.state.waves.coming = case[1]
		_fake.state.buildings.placed = [] if case[2] == null else [gun.merged(case[2], true)]
		_check(HintRules._drill(_fake.snapshot(), seen).is_empty() != case[3], "after a gun or the first wave: %s" % [case])
	_fake.state.buildings.placed = []
	_fake.state.fall = 4
	_say_event("building_placed", {"building": 1, "kind": "powder_workshop", "x": 1, "y": 1, "ready_at_step": 0})
	_check(not Lessons.knows("drill"), "a workshop is no drill")
	_say_event("building_placed", {"building": 2, "kind": "sulphur_drill", "x": 1, "y": 1, "ready_at_step": 0})
	_check(Lessons.knows("drill"), "building one is enough")

	chains.works = [{"building": 2, "makes": "sulphur", "state": "stopped", "lacks": null, "stocks": []}]
	_look()
	await tree.process_frame
	_check(_hints._hint.is_empty(), "a drill alone needs no belt yet")
	chains.works.append({"building": 1, "makes": "powder", "state": "stopped", "lacks": "sulphur", "stocks": []})
	_look()
	await tree.process_frame
	_check(_glows("Build") or _glows("Belt"), "the way to the belts glows")
	_advance(5.1)
	await tree.process_frame
	_check(_words() == "Press Belt, then drag from the drill to the workshop.", "the first belt: " + _words())
	chains.belts.append({"id": 1, "from": 2, "to": 1, "goods": "sulphur", "route": [{"x": 1, "y": 1}, {"x": 999, "y": 1}],
			"tiles": 1, "goods_an_hour": 0, "goods_a_fall": 0, "cuts": [], "waits": false, "ready_at_step": 0, "refund": 0})
	_say_event("belt_laid", {"belt": 1, "from": 2, "to": 1, "goods": "sulphur", "x": 1, "y": 1, "metal": 1, "ready_at_step": 0})
	_look()
	await tree.process_frame
	_check(_words() == "Press Belt, then drag from the workshop to the outpost.", "then the second: " + _words())
	_say_event("belt_laid", {"belt": 2, "from": 1, "to": null, "goods": "powder", "x": 1, "y": 1, "metal": 1, "ready_at_step": 0})
	await tree.process_frame
	_check(Lessons.knows("belts") and _words() == "", "then it is learned")

	chains.pad[0].count = 1
	_look()
	_check(_hints._hint.is_empty(), "powder is good for nothing while guns and charges are off")
	_fake.state["charges"] = {"goods": "powder", "goods_each": 5, "gather_times": 4, "least_rare_metal": 10, "crews": []}
	_fake.state.buildings.kinds[0]["powder"] = {"goods": "powder", "goods_each": 5, "damage_per_second": 20}
	_look()
	await tree.process_frame
	_advance(2.1)
	await tree.process_frame
	_check(_words() == "Guns load powder as machines come. Loaded guns hit 2× as hard.", "the first powder: " + _words())
	_sim.paused = false
	_hints._count_reading(Hints.READ_TIME)
	_sim.paused = true
	_check(Lessons.knows("powder"), "once")

	_look()
	await tree.process_frame
	_check(_hints._hint.is_empty(), "no charge without enough powder")
	chains.pad[0].count = 9
	_fake.state.charges["guns_need"] = 5
	_look()
	await tree.process_frame
	_check(_hints._hint.is_empty(), "nor with only what the guns need")
	_fake.state.charges.guns_need = 0
	_look()
	await tree.process_frame
	_advance(5.1)
	await tree.process_frame
	var why := " That crew gathers the next rich slag 4× as fast. Rich slag holds 10 rare metal or more."
	_check(_words() == "Choose a crew to carry a powder charge." + why, "enough for a charge: " + _words())
	# Too small for every order at once.
	tree.root.size = Vector2i(801, 360)
	orders.toggle_crew(1)
	_look()
	await tree.process_frame
	await tree.process_frame
	_check(_words() == "Press Crew orders, then Get charge." + why and _glows("CrewOrdersOpen"), "the way to the button: " + _words())
	(_control("CrewOrdersOpen") as Button).button_pressed = true
	for frame in 3:
		await tree.process_frame
	_look()
	await tree.process_frame
	_check(_words() == "Press Get charge." + why and _glows("GetCharge"), "then the button: " + _words())
	(_control("GetCharge") as Button).pressed.emit()
	_check(_fake.command.get("type") == "fetch_charge", "which sends the crew")
	_fake.state.charges.crews = [1, 2, 3]
	_look()
	await tree.process_frame
	_check(_hints._hint.is_empty(), "nobody is left who needs one")
	_say_event("crew_ordered", {"crew": 1, "task": "fetch_charge", "x": 8192, "y": 8192})
	_check(Lessons.knows("charge"), "one order is enough")
	tree.root.size = Vector2i(1280, 720)
	orders.clear()
	Lessons.forget_all()


func test_first_level() -> void:
	_begin_wave_run()
	Lessons.learn("repair")
	_fake.state.merge({"fall": 2, "metal": 200}, true)
	_fake.state.waves.coming = _wave(3, "in_calm")
	_look()
	await tree.process_frame
	_check(_hints._hint.get("lesson") == "build_gun", "nothing while levels are off")
	_fake.state["levels"] = {"level": 1, "top_level": 3, "next": {"metal_cost": 90, "rare_metal_cost": 0}, "specialists": []}
	_look()
	await tree.process_frame
	_check(_hints._hint.get("lesson") == "build_gun", "a first gun comes before it")
	Lessons.learn("build_gun")
	_look()
	await tree.process_frame
	_check(_hints._hint.is_empty(), "also once that hint was read, until the first wave is beaten")
	var gun := {"id": 1, "kind": "ground_gun", "x": 4000, "y": 9000, "width": 2, "depth": 2, "health": 40, "max_health": 40,
			"ready_at_step": 0, "setup_steps_left": 0, "carried_by": null, "target": null}
	_fake.state.buildings.placed = [gun]
	_fake.state.metal = 89
	_look()
	await tree.process_frame
	_check(_hints._hint.is_empty(), "nothing that cannot be paid for")
	_fake.state.metal = 90
	_look()
	await tree.process_frame
	_check(_glows("Build") and _words() == "", "the way to it glows first")
	_advance(5.1)
	await tree.process_frame
	_check(_words() == "Press Build, then Level up. The next level brings a crew that you pick. Later waves are bigger.", "then words: " + _words())
	_fake.state["fighters"] = {"metal_cost": 90, "ready_seconds": 10, "most": 2, "ready_at_steps": [], "max_health": 150, "reach": 512,
			"damage_per_second": 15, "wreck_metal": 30, "all": []}
	_look()
	await tree.process_frame
	_check(_hints._hint.why == ["hints.level.crew", "hints.level.rigs", "hints.level.waves.both"], "with rigs, there is room for more of them")
	_fake.state.fighters.most = 4
	_look()
	await tree.process_frame
	_check("hints.level.rigs" not in _hints._hint.why, "but not if the next level has no more room")
	_fake.state.erase("fighters")
	hud.orders.menu._press()
	_look()
	await tree.process_frame
	_check(_glows("LevelUp") and not _glows("Build"), "with the list open, its own button glows")
	_check(_hints._hint.words == "hints.level", "and the words name only that one")
	hud.orders.menu.close()
	_look()
	await tree.process_frame
	_fake.state.waves.here = _wave(3, "in_calm")
	_look()
	await tree.process_frame
	_check(_hints._hint.get("lesson") != "level", "not while machines walk")
	_fake.state.waves.here = null
	_look()
	await tree.process_frame
	_advance(5.1)
	_sim.set_paused(false)
	await _wait(15.1)
	_sim.set_paused(true)
	_look()
	await tree.process_frame
	_check(_hints._hint.is_empty() and not Lessons.knows("level"), "read once, it is over for this calm")
	_fake.state.waves.coming = null
	for fall: int in [3, 4]:
		_fake.state.fall = fall
		_look()
		await tree.process_frame
		_check(_hints._hint.get("lesson") == "level", "and comes back in the next one")
		_advance(5.1)
		_sim.set_paused(false)
		await _wait(15.1)
		_sim.set_paused(true)
	_fake.state.fall = 5
	_look()
	await tree.process_frame
	_check(_hints._hint.is_empty(), "three calms are enough for one run")
	_sim.started.emit(2)
	_look()
	await tree.process_frame
	_check(_hints._hint.get("lesson") == "level", "the next run starts again")
	_say_event("level_bought", {"level": 2, "crew": 4, "name": "Slate", "specialist": "builder", "metal": 90, "rare_metal": 0})
	_look()
	await tree.process_frame
	_check(Lessons.knows("level") and _hints._hint.is_empty(), "never again after a level was bought")
	Lessons.forget_all()


func test_buttons_glow() -> void:
	# Too small for every order at once.
	tree.root.size = Vector2i(801, 360)
	_begin_run(true)
	_look()
	await tree.process_frame
	_check(not _glows("Build"), "nothing glows that costs too much")
	_fake.state.merge({"metal": 60, "rare_metal": 30}, true)
	_fake.state.crews[1].merge({"health": 0, "can_be_treated": true}, true)
	_look()
	await tree.process_frame
	_check(_glows("Build") and _glows("Crew2"), "the shield behind Build and the crew can both be paid for")
	_check(_control("Build").accessibility_description == "You can pay for this now.", "a screen reader says so")
	orders.toggle_crew(2)
	_look()
	await tree.process_frame
	await tree.process_frame
	_check(_glows("CrewOrdersOpen") and not _glows("Crew2"), "then the button that Treat is behind")
	(_control("CrewOrdersOpen") as Button).button_pressed = true
	await tree.process_frame
	_look()
	await tree.process_frame
	await tree.process_frame
	_check(_glows("Treat") and not _glows("CrewOrdersOpen"), "Treat glows once it is in sight")
	tree.root.size = Vector2i(1280, 720)
	_fake.state.phase = "warning"
	_look()
	await tree.process_frame
	await tree.process_frame
	_check(not _glows("Build"), "no shopping during a warning")
	_check(_control("Build").accessibility_description == "", "a screen reader is silent again")
	_fake.state.phase = "salvage"
	_say_event("shield_placed", {"shield": 1, "x": 0, "y": 0, "ready_at_step": 0})
	_check(not Lessons.knows("new_shield"), "moving a shield is not buying one")
	_say_event("crew_recovered", {"crew": 2, "x": 0, "y": 0, "rare_metal_paid": 0})
	_check(not Lessons.knows("treat"), "healing in the shelter is not treating")
	_say_event("shield_placed", {"shield": 2, "x": 0, "y": 0, "ready_at_step": 0})
	_say_event("crew_recovered", {"crew": 2, "x": 0, "y": 0, "rare_metal_paid": 5})
	await tree.process_frame
	await tree.process_frame
	_check(not _glows("Build") and not _glows("Treat"), "both stop for good")


func test_glow_outlives_its_button() -> void:
	var gone := Button.new()
	hud.add_child(gone)
	_hints._light("test", gone)
	gone.free()
	_hints._light("test", _control("Speed2"))
	_check(_glows("Speed2"), "a glow moves on when its button is gone")
	_hints._light("test", null)


func test_nothing_to_do() -> void:
	_begin_run(true)
	_fake.state.fall = 2
	_look()
	await tree.process_frame
	Lessons.forget_all()
	for lesson: String in ["gather", "repair"]:
		Lessons.learn(lesson)
	_fake.state.merge({"metal": 60, "rare_metal": 30}, true)
	_look()
	await tree.process_frame
	_advance(20.0)
	await tree.process_frame
	_check(_glows("Build") and not _glows("Speed4"), "the speed waits while something can be paid for")
	_fake.state.metal = 0
	_look()
	await tree.process_frame
	_advance(14.0)
	await tree.process_frame
	_check(not _glows("Speed4"), "not at once")
	_advance(2.0)
	await tree.process_frame
	_check(_glows("Speed4"), "the fastest speed glows when no crew has work")
	_advance(10.0)
	await tree.process_frame
	await tree.process_frame
	_check(not _glows("Speed4") and Lessons.knows("speed"), "once")


func test_small_screens() -> void:
	Lessons.forget_all()
	var area: SafeArea = hud.get_node("SafeArea")
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			tree.root.size = size
			_begin_run(true)
			hud.report.show_report("Fall 1", "One line.\n".repeat(4), false)
			hud.notice.show_notice("Slag will land in the striped rings, and usually hurts crews up to the dashed ones.")
			_look()
			await tree.process_frame
			_advance(5.1)
			for frame in 12:
				await tree.process_frame
			var when := "at %s, text at %s" % [size, factor]
			var panel := _control("HintPanel")
			_check(hud.hint.has_hint(), "there is a hint " + when)
			if factor == 1.0 and size.y > size.x:
				_check(panel.visible, "it shows " + when)
			if panel.visible:
				var rect := panel.get_global_rect()
				_check(tree.root.get_visible_rect().encloses(rect), "it is on the screen " + when)
				for part: String in ["TopScroll", "NoticePanel", "OrderScroll", "OrderBar"]:
					_check(not rect.grow(-1).intersects(_control(part).get_global_rect()), "it covers no %s %s" % [part, when])
			hud.notice.hide()
			hud.report.hide()
			for frame in 12:
				await tree.process_frame
			# A small phone held sideways has no room for words this large. The map still points.
			_check(panel.visible or factor > 1.0 and size.x > size.y, "it comes back when there is room " + when)
			_check(_hints._mark.visible, "the map points it out " + when)
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	area._fit_screen()


## What to tap comes first. What the shelter does is left out where there is no room for it.
func test_shelter_words_fit() -> void:
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			tree.root.size = size
			_begin_run(true)
			_fake.state.phase = "warning"
			_look()
			await tree.process_frame
			for chosen in [0, 1]:
				if chosen != 0:
					orders.toggle_crew(chosen)
					hud.notice.hide()
				_advance(5.1)
				for frame in 12:
					await tree.process_frame
				var panel := _control("HintPanel")
				var when := "at %s, text at %s, crew %d" % [size, factor, chosen]
				# Large words leave it out on a low screen only, as the bar leaves room upright.
				_check((" heal " in _words()) == (factor == 1.0 or size.y > size.x), "all of it only where that fits %s: %s" % [when, _words()])
				_check(panel.visible or factor > 1.0 and size.x > size.y, "the words fit " + when)
				if size.y > size.x:
					_check("keeps slag off" in _words(), "with the reason %s: %s" % [when, _words()])
				_check(_hints._mark.visible, "the map points at the outpost " + when)
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	(hud.get_node("SafeArea") as SafeArea)._fit_screen()


func test_message_at_the_top() -> void:
	_begin_run(true)
	_look()
	await tree.process_frame
	_advance(5.1)
	await tree.process_frame
	hud.notice.show_notice("A message.")
	hud.notice.top_level = true
	hud._share_height()
	var gap := hud.notice.get_parent() as Control
	_check(hud.hint.visible and is_equal_approx(hud.hint.get_global_rect().end.y, gap.get_global_rect().end.y),
			"a hint is just above the buttons when the message is elsewhere")
	hud.notice.top_level = false
	hud._share_height()
	_check(hud.hint.get_global_rect().end.y < gap.get_global_rect().end.y - 20.0, "and above a message that is there")
	hud.notice.hide()


func test_list_says_hints() -> void:
	_begin_run(true)
	_look()
	await tree.process_frame
	hud.targets.open()
	_advance(5.1)
	await tree.process_frame
	_check("glowing metal" in _text("ListMessage"), "the open list says the hint")
	_check(_control("Hint").accessibility_live == AccessibilityServer.LIVE_OFF, "and nothing else does")
	hud.targets.close()


func test_less_movement() -> void:
	Motion.reduced = true
	_begin_run(true)
	_look()
	await tree.process_frame
	await tree.process_frame
	_check(_hints._mark._arrow.position.y == HintMark.ARROW_HEIGHT, "the arrow stands still")
	Motion.reduced = false


func test_settings() -> void:
	Lessons.learn("repair")
	_main.open_settings()
	var box: CheckButton = _main.settings.find_child("ShowHints", true, false)
	_check(box.button_pressed, "hints start on")
	box.button_pressed = false
	_check(not Hints.wanted(), "and can be turned off")
	(_main.settings.find_child("HintsAgain", true, false) as Button).pressed.emit()
	_check(not Lessons.knows("repair"), "a player can see them all again")
	_main._close_settings()
	Settings.clear(Hints.SECTION)


## A new player comes from the menu, and goes back to it.
func test_with_the_menu() -> void:
	var with_menu := Main.with_menu
	Main.with_menu = true
	Lessons.forget_all()
	_main.show_screen(&"menu")
	await tree.process_frame
	# Not with the button for a new run, because that could touch a real saved one.
	_open_region()
	_begin_run(false)
	await _wait(5.5)
	_check(orders.chosen_crew() == 1 and _hints._mark.visible, "the first hint comes in a run from the menu")
	_check(_words() == "Tap the glowing metal.", "with its words: " + _words())
	_say_event("crew_ordered", {"crew": 1, "task": "gather", "x": 1, "y": 1})
	_main.show_screen(&"menu")
	await tree.process_frame
	_main.open_settings()
	(_main.settings.find_child("HintsAgain", true, false) as Button).pressed.emit()
	_main._close_settings()
	_check(not Lessons.knows("gather"), "the menu's settings can bring them all back")
	Lessons.learn("gather")
	_open_region()
	_begin_run(false)
	await tree.process_frame
	_check(orders.chosen_crew() == 0, "what was learned holds in the next run")
	Main.with_menu = with_menu


## The shortest warning planned is 30 seconds. Words must come in time to act on them.
func test_words_fit_a_short_warning() -> void:
	var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://data/phases.json"))
	var warning := minf(rules.warning_seconds, 30.0)
	var move_ends := warning - HintRules.setup_seconds() - HintRules.TIME_TO_MOVE
	_check(move_ends - HintRules.PATIENCE[Lessons.MOVE_SHIELD] >= 5.0, "time to read how to move a shield")
	_check(warning - HintRules.PATIENCE[Lessons.SHELTER] >= 25.0, "time to walk home")
	_check(warning - HintRules.PATIENCE[Lessons.BEACON] >= 20.0, "time to place a beacon")


func _open_region() -> void:
	_main.show_screen(&"region")
	_find_parts()
	_hints = screen.get_node("Hints")


func _begin_run(begun: bool) -> void:
	_sim.make_sim = func() -> Object: return FakeSim.new()
	_sim.start(1)
	_fake = _sim._sim
	if begun:
		_sim.set_paused(false)
		_sim.set_paused(true)
		orders.clear()
	hud.notice.hide()


## A run with guns and waves, for a player who knows how to gather.
func _begin_wave_run() -> void:
	Lessons.forget_all()
	Lessons.learn("gather")
	_begin_run(true)
	_fake.state["buildings"] = {"placed": [], "kinds": [{"kind": "ground_gun", "width": 2, "depth": 2,
			"price": {"metal": 60, "rare_metal": 0}, "build_seconds": 1, "max_health": 40, "damage_per_size": 20,
			"setup_seconds": 10, "reach": 2048, "damage_per_second": 10}]}
	_fake.state["waves"] = {"coming": null, "here": null, "phase_waits_until_step": null, "enemies": [], "reach": 384,
			"pad_damage_per_second": 1, "crew_damage_per_second": 5, "damage_per_size": 50, "crew_hits_for_per_second": 3}


func _wave(fall: int, timing: String) -> Dictionary:
	return {"fall": fall, "last_stand": false, "timing": timing, "kind": "marcher", "count": 3, "to_come": 3, "left": 3,
			"route": [{"x": 0, "y": 8192}, {"x": 8192, "y": 8192}]}


## Shows a changed state, without any time passing.
func _look() -> void:
	_sim.advanced.emit(_fake.steps)


## Lets this many seconds of the game pass.
func _advance(seconds: float) -> void:
	_fake.steps += ceili(seconds * _fake.steps_per_second())
	_look()


## Lets this many seconds pass on the clock.
func _wait(seconds: float) -> void:
	await tree.process_frame
	(screen.get_node("Hints") as Hints)._process(seconds) if Hints.enabled else null
	await tree.process_frame


func _words() -> String:
	return _text("Hint") if hud.hint.has_hint() else ""


func _glows(button: String) -> bool:
	return _control(button).get_children().any(
			func(child: Node) -> bool: return child is HintGlow and not child.is_queued_for_deletion())


func _say_event(type: String, fields: Dictionary) -> void:
	_sim.event_received.emit(fields.merged({"type": type, "step": _fake.steps}))
