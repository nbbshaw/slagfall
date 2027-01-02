extends "screen_test.gd"
## What taps and buttons order the simulation to do.


func test_crew_orders() -> void:
	var sim := _new_paused_run()
	await tree.process_frame
	await _tap(_on_screen(12000, 11000))
	_check("Choose a crew" in _text("Notice"), "a tap with no crew chosen says what to do")
	sim.command = {}
	hud.notice.hide()
	await _tap(_centre("Shelter"))
	_check(sim.command.is_empty() and "Choose a crew" in _text("Notice"), "so does an order with no crew chosen")
	_check((_control("Treat") as Button).disabled and not _control("CrewOrdersOpen").visible, "what only one crew can do waits for a choice")

	await _tap(_centre("Crew2"))
	_check(_pressed("Crew2"), "a crew's button chooses it")
	await _tap(_on_screen(12000, 11000))
	_check(sim.command.type == "move_crew" and sim.command.crew == 2, "a tap on ground sends the chosen crew")
	_check(absi(sim.command.x - 12000) < 30 and absi(sim.command.y - 11000) < 30, "the crew goes where the tap was")
	_check(view._crews[2]._goal.visible, "the order shows on the map, even while paused")
	_check(not view._crews[1]._goal.visible, "only the chosen crew is sent")
	_check(not (screen.get_node("Ground") as Ground)._marker.visible, "an order takes away the tile marker")

	orders.toggle_crew(2)
	await _tap(_on_screen(6000, 6000))
	_check(sim.command.type == "gather" and sim.command.pile == 4, "a tap on metal gathers it")
	orders.toggle_crew(2)
	await _tap(_on_screen(8192, 6000))
	_check(sim.command.type == "repair_shield" and sim.command.shield == 1, "a tap on a shield repairs it")
	orders.toggle_crew(2)
	await _tap(_on_screen(8192, 8192))
	_check(sim.command.type == "shelter_crew" and sim.command.crew == 2, "a tap on the pad shelters")
	orders.toggle_crew(2)
	await _tap(_on_screen(8192 + 580, 8192))
	_check(sim.command.type == "shelter_crew", "a tap near the edge of the pad shelters too")
	sim.state.crews[0].merge({"x": 6000, "y": 6000, "target_x": 6000, "target_y": 6000}, true)
	orders.toggle_crew(2)
	await _tap(_on_screen(6000, 6000))
	_check(sim.command.type == "gather" and sim.command.crew == 2, "a second crew can gather where one works")
	orders.toggle_crew(2)
	for frame in 2:
		await tree.process_frame
	_check((_control("RepairPad") as Button).disabled, "a whole pad cannot be repaired")
	sim.state.pad.health = 60
	_sim.advanced.emit(sim.steps)
	await _tap(_centre("RepairPad"))
	_check(sim.command.type == "repair_pad" and sim.command.crew == 2, "a button repairs the pad")
	orders.toggle_crew(2)
	for frame in 2:
		await tree.process_frame
	await _tap(_centre("Shelter"))
	_check(sim.command.type == "shelter_crew", "a button shelters")
	orders.toggle_crew(2)
	for frame in 2:
		await tree.process_frame
	await _tap(_centre("RepairShield"))
	_check(sim.command.type == "repair_shield", "a button repairs the closest damaged shield")
	orders.toggle_crew(2)
	sim.state.shields[0].y = 8192
	await _tap(_on_screen(8192, 8192))
	_check(sim.command.type == "shelter_crew", "a tap on the pad shelters, even with a shield on it")

	await _tap(_on_screen(10000, 9500))
	_check(orders.chosen_crew() == 3, "touching another crew chooses it instead")
	await _tap(_on_screen(10000, 9500) + Vector2(24, 0))
	_check(sim.command.type == "move_crew" and sim.command.crew == 3, "a chosen crew can be sent a short way")
	_check(not _pressed("Crew3") and orders.chosen_crew() == 0, "an order lets go of its crew")
	sim.command = {}
	await _tap(_on_screen(12000, 11000))
	_check(sim.command.is_empty(), "so the next tap sends nobody away")
	await _tap(_centre("Crew3"))
	_check(_pressed("Crew3"), "its button chooses it again")
	await _tap(_centre("Crew3"))
	_check(not _pressed("Crew3"), "a chosen crew's button lets it go")
	_check("no longer chosen" in _text("Notice"), "and says so")


func test_one_press_lets_go() -> void:
	var sim := _new_paused_run()
	sim.state.piles[0].merge({"x": 9500, "y": 11500}, true)
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	var crew: Dictionary = sim.state.crews[2]
	var at := _on_screen(crew.x, crew.y)
	await _tap(at)
	_check(orders.chosen_crew() == 3, "a touch chooses a crew")
	await _tap(at)
	_check(orders.chosen_crew() == 0 and sim.command.is_empty(), "a second touch lets it go, and sends it nowhere")
	for refused: bool in [false, true]:
		await _tap(at)
		sim.refusal = "no_way_there" if refused else ""
		await _tap(_on_screen(12000, 11000))
		_check(orders.chosen_crew() == (3 if refused else 0), "only a refused order keeps the crew")
	_check("no longer chosen" not in _text("Notice"), "and the reason for it stays in sight")
	await _tap(at)
	_check(orders.chosen_crew() == 0, "one touch lets go after a refused order too")


func test_it_says_what_work_a_crew_leaves() -> void:
	var sim := _new_paused_run()
	var crew: Dictionary = sim.state.crews[0]
	orders.toggle_crew(1)
	for task: String in LeftWork.WORK:
		crew.task = task
		orders.command_given.emit({"type": "move_crew", "crew": 1, "x": 12000, "y": 12000})
		var text := _text("Notice")
		_check(text.begins_with(crew.name + " stops ") and text.ends_with(" to walk elsewhere."), "%s: %s" % [task, text])
		_check(crew.task == "move", "the order goes through at once")
	hud.notice.hide()
	for task: String in ["idle", "move", "gather"]:
		crew.task = task
		orders.command_given.emit({"type": "move_crew", "crew": 1, "x": 9000, "y": 12000})
		_check(not hud.notice.visible, "nothing is lost by leaving " + task)
	crew.task = "repair_pad"
	sim.refusal = "no_way_there"
	orders.command_given.emit({"type": "move_crew", "crew": 1, "x": 12000, "y": 12000})
	_check("stops" not in _text("Notice"), "a refused order takes nobody away")


func test_it_says_what_the_shelter_does() -> void:
	var sim := _new_paused_run()
	var crews: Array = sim.state.crews
	var rules: Dictionary = JSON.parse_string(FileAccess.get_file_as_string("res://data/crews.json"))
	var ends := "%d health a second." % rules.heal_per_second
	var send_in := func(id: int) -> String:
		hud.notice.hide()
		orders.command_given.emit({"type": "shelter_crew", "crew": id})
		return _text("Notice") if hud.notice.visible else ""
	var said: String = send_in.call(1)
	_check(said == "Once inside the shelter, %s is safe from slag and heals %s" % [crews[0].name, ends], "the first time: " + said)
	_check(send_in.call(1) == "" and send_in.call(2) == "", "then not again for crews that are well")
	crews[2].health = 40
	said = send_in.call(3)
	_check((crews[2].name + " is safe") in said and said.ends_with(ends), "but for one that is hurt: " + said)
	_check(send_in.call(3) == "", "the same order again changes nothing")
	crews[2].task = "repair_pad"
	said = send_in.call(3)
	_check("stops repairing" in said and "safe" not in said, "work that is left comes first: " + said)
	crews[2].task = "idle"
	sim.refusal = "no_way_there"
	_check("safe" not in send_in.call(3), "a refused order says nothing about it")
	sim.refusal = ""
	_new_paused_run()
	_check("is safe from slag" in send_in.call(1), "a new run says it again")


func test_words_about_the_shelter() -> void:
	var crew := {"id": 1, "name": "Ember", "task": "shelter", "health": 40, "max_health": 100, "x": 5, "y": 5,
			"target_x": 5, "target_y": 5}
	_check(ShelterWords.is_healing(crew), "a hurt crew inside heals")
	for other: Dictionary in [{"x": 900}, {"health": 100}, {"health": 0}, {"task": "idle"}]:
		_check(not ShelterWords.is_healing(crew.merged(other, true)), "but not with %s" % other)
	for state: Array in [[40, "Healing", "Heals"], [100, "Safe", "Safe"]]:
		crew.health = state[0]
		_check(tr(hud.orders._task(crew)) == state[1] and hud.orders._short_task(crew) == state[2], "its button says %s" % [state])
	var two := ShelterWords.for_crews([crew, crew.merged({"name": "Flint"}, true)])
	_check(two.begins_with("Once inside the shelter, Ember and Flint are safe from slag and heal ") and two.ends_with(" each."), two)


func test_a_repair_without_metal_says_what_it_needs() -> void:
	var sim := _new_paused_run()
	var shield: Dictionary = sim.state.shields[0]
	shield.merge({"health": 41, "max_health": 100}, true)
	sim.state.metal = 0
	_sim.advanced.emit(sim.steps)
	orders.toggle_crew(1)
	orders.pick({"kind": "shield", "id": 1, "x": shield.x, "y": shield.y})
	_check(sim.command.type == "repair_shield", "the order goes through: %s" % sim.command)
	_check(_text("Notice") == "Order given, but you lack metal: this needs 30.", "and says at once what it lacks: " + _text("Notice"))
	_sim.event_received.emit({"type": "crew_finished", "step": 1, "crew": 1, "x": 0, "y": 0, "reason": "no_metal"})
	_check("needs 30" in _text("Notice"), "a crew that stops at once does not wipe that away")
	hud.notice.hide()
	_sim.event_received.emit({"type": "crew_finished", "step": 1, "crew": 1, "x": 0, "y": 0, "reason": "no_metal"})
	_check("no metal left" in _text("Notice"), "later it does say that it stopped")
	sim.refusal = "crew_down"
	orders.command_given.emit({"type": "repair_shield", "crew": 1, "shield": 1})
	_check("needs" not in _text("Notice"), "a refused order has another reason")
	sim.refusal = ""
	sim.state.metal = 1
	hud.notice.hide()
	orders.command_given.emit({"type": "repair_shield", "crew": 1, "shield": 1})
	_check(not hud.notice.visible, "with some metal it can begin")
	for crew in [0, 1]:
		sim.state.crews[crew].merge({"task": "repair_shield", "target_x": shield.x, "target_y": shield.y}, true)
	orders.command_given.emit({"type": "repair_shield", "crew": 2, "shield": 1})
	_check(_text("Notice") == "More crews won't finish this: it needs 30 metal, and you have 1.", "a second crew does not help: " + _text("Notice"))
	sim.state.metal = 30
	hud.notice.hide()
	orders.command_given.emit({"type": "repair_shield", "crew": 2, "shield": 1})
	_check("More crews" not in _text("Notice") or not hud.notice.visible, "with enough for all of it, it does")


func test_what_every_kind_of_repair_needs() -> void:
	var half := {"id": 7, "health": 10, "max_health": 40}
	var now := {"metal": 0, "repair_metal_per_second": 1, "repair_health_per_second": 2, "pad": half, "shields": [half],
			"buildings": {"placed": [half]}, "trucks": {"placed": [half]}, "roads": {"repair_metal_per_tile": 1, "cut": [100, 101, 166, 900]},
			"chains": {"belts": [{"id": 7, "cuts": [{"x": 0, "y": 0}, {"x": 256, "y": 0}]}]}}
	var at := RoadShape.middle_of(101)
	for case: Array in [[{"type": "repair_pad"}, 15], [{"type": "repair_shield", "shield": 7}, 15], [{"type": "repair_building", "building": 7}, 15],
			[{"type": "repair_truck", "truck": 7}, 15], [{"type": "repair_belt", "belt": 7}, 4], [{"type": "repair_road", "x": at.x, "y": at.y}, 3]]:
		var words := RepairMetal.words(case[0], now)
		_check(words.ends_with("needs %d." % case[1]), "%s: %s" % [case[0].type, words])
		_check(RepairMetal.words(case[0], now.merged({"metal": 2}, true)).is_empty(), "nothing with metal for " + case[0].type)
	_check(RepairMetal.words({"type": "move_crew"}, now).is_empty(), "nor for other orders")
	half.health = 40
	_check(RepairMetal.words({"type": "repair_pad"}, now).is_empty(), "nor for what is whole")


func test_words_for_every_kind_of_left_work() -> void:
	var was := {"id": 1, "name": "Ember", "task": "repair_shield", "health": 100, "target_x": 100, "target_y": 100}
	for task: String in LeftWork.WORK + LeftWork.OTHERS:
		var words := LeftWork.words([was], [was.merged({"task": task, "target_x": 9000}, true)])
		_check(words.begins_with("Ember stops repairing the shield to ") and "screen." not in words, words)
	_check(LeftWork.words([was], [was.merged({"task": "raise_wall"}, true)]) == "Ember stops repairing the shield to raise the wall.", "both are named")
	_check(LeftWork.words([was], [was.duplicate()]).is_empty(), "the same order again changes nothing")
	_check(LeftWork.words([was], [was.merged({"task": "idle", "health": 0}, true)]).is_empty(), "one that is down left nothing")
	var other := was.merged({"id": 2, "name": "Flint", "task": "raise_wall"}, true)
	var gone := [was.merged({"task": "move"}, true), other.merged({"task": "move"}, true)]
	_check(LeftWork.words([was, other], gone) == "Ember and Flint stop their work for this order.", LeftWork.words([was, other], gone))


## A badge stands well away from its crew, often over metal that another crew could be sent to.
func test_badges_of_crews() -> void:
	var sim := _new_paused_run()
	sim.state.piles[0].merge({"x": 11000, "y": 11000}, true)
	_sim.advanced.emit(sim.steps)
	view.draw(0.0)
	await tree.process_frame
	var badge: MapLabel = view._crews[3].number
	# Moves the crew so that its badge lies right over the metal.
	var off := _on_screen(11000, 11000) - badge._rect_on_screen(_camera).get_center()
	var to := Ground.to_units(_camera.ground_at(_camera.unproject_position(view.crew_body(3).global_position) + off))
	sim.state.crews[2].merge({"x": to.x, "y": to.y, "target_x": to.x, "target_y": to.y}, true)
	_sim.advanced.emit(sim.steps)
	view.draw(0.0)
	await tree.process_frame
	var middle := badge._rect_on_screen(_camera).get_center()
	_check(middle.distance_to(_on_screen(11000, 11000)) < 20.0, "the badge is over the metal")
	sim.command = {}
	await _tap(_centre("Crew2"))
	await _tap(middle)
	_check(orders.chosen_crew() == 3 and sim.command.is_empty(), "a tap on another crew's badge chooses it, and orders nothing")
	await _tap(middle)
	_check(orders.chosen_crew() == 0 and sim.command.is_empty(), "a tap on the chosen crew's own badge lets it go")
	await _tap(middle)
	_check(orders.chosen_crew() == 3, "a badge also chooses with nothing chosen")
	await _tap(_centre("Crew2"))
	badge.hide()
	await _tap(middle)
	_check(sim.command.type == "gather" and sim.command.crew == 2, "a hidden badge takes no taps")
	badge.show()

	# Crews in the shelter are out of sight, but their badges show above it.
	sim.state.crews[2].merge({"x": 8192, "y": 8192, "target_x": 8192, "target_y": 8192, "task": "shelter"}, true)
	_sim.advanced.emit(sim.steps)
	view.draw(0.0)
	await tree.process_frame
	_check(CrewShape.is_sheltered(sim.state.crews[2]) and badge.is_visible_in_tree(), "crew 3 is in the shelter")
	sim.command = {}
	await _tap(badge._rect_on_screen(_camera).get_center())
	_check(orders.chosen_crew() == 3 and sim.command.is_empty(), "the badge of a crew in the shelter chooses it")


func test_domes() -> void:
	var sim := _new_paused_run()
	await tree.process_frame
	await _tap(_on_screen(8192 + 900, 6000))
	_check(orders.chosen_shield() == 1, "a tap anywhere on a dome chooses its shield")
	orders.clear()
	await _tap(_camera.unproject_position(Ground.to_world(8192, 6000) + Vector3.UP * 15.9))
	_check(orders.chosen_shield() == 1, "so does one on the top of the dome")
	orders.clear()
	await _tap(_centre("Crew2"))
	await _tap(_on_screen(8192 + 900, 6000))
	_check(sim.command.type == "repair_shield" and sim.command.shield == 1, "a crew repairs a damaged shield, not %s" % sim.command)
	sim.state.phase = "warning"
	_sim.advanced.emit(sim.steps)
	orders.toggle_crew(2)
	await _tap(_on_screen(8192 + 900, 6000))
	_check(sim.command.type == "move_crew", "but under a warning, it goes where it is safe")
	sim.state.phase = "calm"
	sim.state.shields[0].health = 100
	_sim.advanced.emit(sim.steps)
	sim.command = {}
	orders.toggle_crew(2)
	await _tap(_on_screen(8192 + 900, 6000))
	_check(sim.command.type == "move_crew", "a crew can still be sent under a whole shield")


func test_near_misses() -> void:
	var sim := _new_paused_run()
	sim.state.shields[0].health = 100
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	await _tap(_centre("Crew2"))
	await _tap(_on_screen(6000, 6000) + Vector2(24, 0))
	_check(sim.command.type == "gather", "a tap just beside metal gathers it")
	orders.toggle_crew(2)
	await _tap(_on_screen(6000, 6000) + Vector2(80, 0))
	_check(sim.command.type == "move_crew", "a tap well away from metal is a trip")
	_camera.look_at_ground(Ground.to_world(6000, 6000))
	_camera.zoom_at(_on_screen(6000, 6000), 0.01)
	await tree.process_frame
	orders.toggle_crew(2)
	await _tap(_on_screen(6000 + 180, 6000))
	_check(sim.command.type == "gather", "a tap on the edge of metal gathers it, from close by")
	orders.toggle_crew(2)
	await _tap(_on_screen(6000 + 180, 6000) + Vector2(20, 0))
	_check(sim.command.type == "gather", "and so does one just outside the edge")
	orders.toggle_crew(2)
	await _tap(_on_screen(6000 + 640, 6000))
	_check(sim.command.type == "move_crew", "a short trip still works, from close by")
	_camera.go_to(Vector3.ZERO)


func test_shield_orders() -> void:
	var sim := _new_paused_run()
	await tree.process_frame
	await _tap_in_build("BuildShield")
	_check(_pressed("BuildShield"), "the shield button waits for a place")
	_check((_control("Build") as Button).disabled and not _control("BuildMenu").visible, "its list closes, and Build is grey meanwhile")
	await _tap(_centre("Build"))
	_check(orders.choice == Orders.Choice.NEW_SHIELD and _text("Notice") == tr("screen.order.placing"), "a press on it drops nothing, and says what to do")
	await _tap(_centre("Cancel"))
	await _tap(_centre("Build"))
	_check(orders.choice == Orders.Choice.NOTHING and _control("BuildMenu").visible, "after Cancel, Build offers all again")
	await _tap(_centre("Cancel"))
	_check(not _control("BuildMenu").visible, "Cancel closes the list")
	sim.state.merge({"metal": 60, "rare_metal": 30}, true)
	_sim.advanced.emit(sim.steps)
	await _tap_in_build("BuildShield")
	await _tap(_on_screen(8192, 8192))
	_check(sim.command.get("type") != "build_shield" and _pressed("BuildShield"), "the next tap marks the place, even on the pad")
	for frame in 2:
		await tree.process_frame
	await _tap(_centre("BuildShieldHere"))
	_check(sim.command.type == "build_shield", "the button builds it there")
	_check(not _pressed("BuildShield"), "one press builds one shield")
	await _tap(_on_screen(8192, 6000))
	_check(orders.chosen_shield() == 1, "touching a shield chooses it")
	_check(_control("Cancel").is_visible_in_tree(), "a chosen shield can be let go")
	sim.command = {}
	await _tap(_on_screen(8192, 6000))
	_check(sim.command.is_empty() and orders.chosen_shield() == 0, "touching it again leaves it in place")
	await _tap(_on_screen(8192, 6000))
	await _tap(_centre("Cancel"))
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
	for danger: Array in [["calm", "gather"], ["warning", "shelter_crew"], ["fall", "shelter_crew"]]:
		orders.toggle_crew(1)
		sim.state.phase = danger[0]
		_sim.advanced.emit(sim.steps)
		await _tap(_on_screen(8192, 8192))
		_check(sim.command.type == danger[1], "metal on the pad in the %s: %s" % danger)
	sim.state.phase = "calm"
	sim.state.piles.pop_back()
	orders.clear()
	_sim.advanced.emit(sim.steps)
	sim.command = {}
	await _tap_in_build("BuildShield")
	await _tap(_centre("More"))
	await _tap(_on_screen(12000, 11000))
	_check(sim.command.is_empty(), "opening More puts away a new shield")
	await _tap(_centre("More"))
	await tree.process_frame
	await _tap(_on_screen(8192, 6000))
	await _tap(_on_screen(12000, 11000))
	_check(sim.command.type == "move_shield" and sim.command.shield == 1, "the next tap moves it")
	_check(orders.choice == Orders.Choice.NOTHING, "one choice moves a shield once")

	sim.refusal = "not_enough_metal"
	await _tap_in_build("BuildShield")
	await _tap(_on_screen(12000, 11000))
	(orders.shield_placer as NewShieldFeature)._confirm()
	_check("Not enough metal" in _text("Notice"), "a refused order says why")


func test_treatment() -> void:
	var sim := _new_paused_run()
	await tree.process_frame
	await _tap(_on_screen(6000, 6000))
	_check("17 rare metal. Only 11 rare in 10 seconds" in _text("Notice"), "metal says what cooling will take")
	orders.toggle_crew(1)
	_check((_control("Treat") as Button).disabled and not (_control("Shelter") as Button).disabled, "a healthy crew takes orders")
	sim.state.crews[0].health = 0
	_sim.advanced.emit(sim.steps)
	_check((_control("Treat") as Button).disabled and (_control("Shelter") as Button).disabled, "a crew that is down takes no orders")
	orders.clear()
	orders.toggle_crew(1)
	_check("Once it is calm" in _text("Notice"), "it says when treatment must wait")
	sim.state.crews[0].can_be_treated = true
	_sim.advanced.emit(sim.steps)
	_sim.event_received.emit({"type": "crew_awaits_treatment", "step": 1, "crew": 1, "x": 0, "y": 0, "rare_metal_cost": 5})
	_check("Flint is down" in _text("Notice") and "5 rare" in _text("Notice"), "calm says who needs treatment, and the price")
	_sim.event_received.emit({"type": "crew_awaits_treatment", "step": 1, "crew": 2, "x": 0, "y": 0, "rare_metal_cost": 5})
	_check("Flint and Ember are down" in _text("Notice"), "it names every crew that is down")
	_sim.event_received.emit({"type": "crew_awaits_treatment", "step": 1, "crew": 3, "x": 0, "y": 0, "rare_metal_cost": 20})
	_check("Flint (5 rare metal)" in _text("Notice") and "Rook (20 rare metal) are down" in _text("Notice"), "each has its own price where they differ")
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "calm", "fall": 2, "ends_at_step": 9})
	_sim.event_received.emit({"type": "crew_awaits_treatment", "step": 1, "crew": 2, "x": 0, "y": 0, "rare_metal_cost": 5})
	_check("Ember is down" in _text("Notice"), "the next calm starts a new list")
	_check(_control("Treat").visible, "a crew that can be treated has a button for it")
	_check("◆5" in _text("Treat"), "the button shows the price")
	await tree.process_frame
	await _tap_crew_order("Treat")
	_check(sim.command.type == "treat_crew" and sim.command.crew == 1, "the button orders treatment, not %s" % sim.command)
	_check(orders.chosen_crew() == 0, "treatment lets go of the crew too")
	orders.toggle_crew(1)
	sim.refusal = "crew_down"
	await _tap(_on_screen(12000, 11000))
	_check("Press Treat" in _text("Notice"), "an order to a crew that is down says how to bring it back")
	_check(orders.chosen_crew() == 1, "a refused order keeps its crew, so the player can correct it")
	sim.refusal = "not_enough_rare_metal"
	await _tap_crew_order("Treat")
	_check("Not enough rare metal" in _text("Notice"), "a refused treatment says why")
	sim.state.outcome = "survived"
	_sim.advanced.emit(sim.steps)
	orders.clear()
	orders.toggle_crew(1)
	_check("run is over" in _text("Notice"), "a finished run promises no treatment")


## What to tap is only worth saying while something waits for the tap.
func test_hints_go_with_the_choice() -> void:
	var sim := _new_paused_run()
	for choose: Callable in [orders.toggle_crew.bind(2),
			func() -> void: orders.pick({"kind": "shield", "id": 1, "x": 8192, "y": 6000})]:
		choose.call()
		_check(_control("NoticePanel").visible, "it says what to tap")
		(_control("More") as Button).button_pressed = true
		_check(orders.choice == Orders.Choice.NOTHING, "opening More drops the choice")
		_check(not _control("NoticePanel").visible, "and its hint: " + _text("Notice"))
		(_control("More") as Button).button_pressed = false
	orders.toggle_new_shield()
	sim.refusal = "not_enough_metal"
	orders.tap(Vector3(100, 0, 100), _camera.unproject_position)
	(orders.shield_placer as NewShieldFeature)._confirm()
	orders.clear()
	_check(_control("NoticePanel").visible, "a refusal stays when the choice goes")
	sim.refusal = ""


## Each grey button says why, and nothing else happens.
func test_a_grey_button_says_why() -> void:
	var sim := _new_paused_run()
	sim.state.pad.health = sim.state.pad.max_health
	sim.state.shields[0].health = sim.state.shields[0].max_health
	tree.root.size = Vector2i(801, 360)
	_sim.advanced.emit(sim.steps)
	for frame in 4:
		await tree.process_frame
	for one: Array in [["RepairPad", "screen.order.outpost_whole"], ["RepairShield", "screen.shield.none_damaged"],
			["Cancel", "screen.order.nothing_chosen"], ["CrewOrdersOpen", "screen.crew.choose"]]:
		for touch: bool in [true, false]:
			hud.notice.show_notice("-")
			sim.command = {}
			var at := _centre(one[0])
			if touch:
				await _tap(at)
			else:
				await _click(at)
			_check((_control(one[0]) as Button).disabled and _text("Notice") == tr(one[1]), "%s says: %s" % [one[0], _text("Notice")])
			_check(sim.command.is_empty() and orders.choice == Orders.Choice.NOTHING, "and does nothing")
	hud.notice.show_notice("-")
	await _touch(0, _centre("RepairPad"), true)
	await _touch(0, _centre("Build"), false)
	_check(_text("Notice") == "-", "a finger that slides away wanted something else")


func test_orders_for_one_crew_take_turns_with_the_others() -> void:
	var sim := _new_paused_run()
	sim.state.crews[1].merge({"health": 0, "can_be_treated": true}, true)
	_sim.advanced.emit(sim.steps)
	for spec: Array in [[Vector2i(801, 360), 1.0], [Vector2i(740, 360), 1.0], [Vector2i(801, 360), 2.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		orders.clear()
		orders.toggle_crew(2)
		for frame in 6:
			await tree.process_frame
		var when := "at %s, %d%% text" % [spec[0], spec[1] * 100]
		var fixed: Array[String] = ["Crew1", "Pause", "More", "Speed1", "CrewOrdersOpen"]
		var before := fixed.map(func(part: String) -> Rect2: return _control(part).get_global_rect())
		await _tap(_centre("CrewOrdersOpen"))
		for frame in 4:
			await tree.process_frame
		_check(_control("Treat").is_visible_in_tree() and not _control("Shelter").is_visible_in_tree(), "they take the places of the others " + when)
		_check(fixed.map(func(part: String) -> Rect2: return _control(part).get_global_rect()) == before, "and everything else stays %s: %s, %s" % [when, before, fixed.map(func(part: String) -> Rect2: return _control(part).get_global_rect())])
		await _tap(_centre("CrewOrdersOpen"))
		for frame in 4:
			await tree.process_frame
		_check(_control("Shelter").is_visible_in_tree() and orders.chosen_crew() == 2, "Back brings them again " + when)
		sim.command = {}
		await _tap_crew_order("Treat")
		_check(sim.command.get("type") == "treat_crew", "an order is given from there " + when)
		_check(not (_control("CrewOrdersOpen") as Button).button_pressed, "and closes them " + when)
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)


## On a computer, where the bar used to be small in a corner, with Treat behind another button.
func test_a_large_screen_shows_every_order_in_the_middle() -> void:
	var sim := _new_paused_run()
	sim.state.crews[1].merge({"health": 0, "can_be_treated": true}, true)
	for size: Vector2i in [Vector2i(1280, 720), Vector2i(1920, 1009), Vector2i(2560, 1494), Vector2i(3840, 2160)]:
		tree.root.size = size
		_sim.advanced.emit(sim.steps)
		orders.clear()
		for frame in 6:
			await tree.process_frame
		var screen := tree.root.get_visible_rect().size
		var names: Array[String] = ["Speed1", "Crew1", "Pause", "More", "Shelter", "RepairPad", "RepairShield", "Build", "Cancel", "Treat"]
		var places := func() -> Array: return names.map(func(part: String) -> Rect2: return _control(part).get_global_rect())
		var before: Array = places.call()
		_check(names.all(func(part: String) -> bool: return _control(part).is_visible_in_tree()) and not _control("CrewOrdersOpen").visible, "all show at %s" % size)
		_check(screen.x <= 1920.0 and screen.y <= 1080.0, "everything grows with the screen: %s at %s" % [screen, size])
		_check(absf((before[2] as Rect2).position.x + (before[-1] as Rect2).end.x - screen.x) <= 2.0, "the bar is in the middle at %s: %s" % [size, before])
		orders.toggle_crew(2)
		for frame in 4:
			await tree.process_frame
		_check(places.call() == before, "choosing a crew moves no button at %s" % size)
		_check((_control("RepairShield") as Button).disabled and (_control("Shelter") as Button).disabled and not (_control("Treat") as Button).disabled,
				"a crew that is down can only be treated")
		orders.clear()
		for opener: String in ["Build", "More"]:
			await _tap(_centre(opener) * tree.root.content_scale_factor)
			for frame in 4:
				await tree.process_frame
			var open := _opened(_control("OrderPanels") if opener == "Build" else hud.setup)
			_check(open.has_area() and absf(open.position.x + open.end.x - screen.x) <= 8.0, "%s opens in the middle at %s: %s" % [opener, size, open])
			await _tap(_centre(opener) * tree.root.content_scale_factor)
	tree.root.size = Vector2i(1280, 720)


## Around everything that shows in these panels.
func _opened(panels: Control) -> Rect2:
	var around := Rect2()
	for panel: Control in panels.find_children("*", "Control", false, false):
		if panel.is_visible_in_tree():
			around = panel.get_global_rect() if not around.has_area() else around.merge(panel.get_global_rect())
	return around


func test_a_crew_that_is_down_shows_what_helps() -> void:
	var sim := _new_paused_run()
	_sim.advanced.emit(sim.steps)
	var treat := _control("Treat") as Button
	_check(treat.disabled and treat.get_meta(&"why") == tr("screen.order.nobody_down"), "nobody needs it")
	sim.state.crews[1].merge({"health": 0, "can_be_treated": false}, true)
	_sim.advanced.emit(sim.steps)
	_check(treat.disabled and "once it is calm" in treat.get_meta(&"why"), "it says when it will be possible")
	orders.toggle_crew(2)
	_check("Once it is calm, press Treat" in _text("Notice") and "◆5" in _text("Notice"), "choosing the crew says what helps, when and the price: " + _text("Notice"))
	orders.clear()
	sim.state.crews[1].can_be_treated = true
	_sim.advanced.emit(sim.steps)
	_check(not treat.disabled and "◆5" in treat.text, "with no crew chosen, the button is ready")
	await tree.process_frame
	await tree.process_frame
	await _tap(_centre("Treat"))
	_check(sim.command.get("type") == "treat_crew" and sim.command.crew == 2, "and helps the one that is down: %s" % sim.command)
	_check(hud.notice.is_visible_in_tree() and "Ember" in _text("Notice") and "◆5" in _text("Notice"), "whose name and price it says: " + _text("Notice"))


func test_a_repair_finds_a_free_crew() -> void:
	var sim := _new_paused_run()
	sim.state.shields.append(sim.state.shields[0].merged({"id": 2, "x": 12000, "y": 12000, "health": 10}, true))
	sim.state.pad.health = 50
	for crew: Dictionary in sim.state.crews:
		crew.merge({"x": 8000, "y": 8000, "target_x": 8000, "target_y": 8000, "task": "gather"}, true)
	sim.state.crews[2].merge({"x": 11000, "y": 11000, "task": "idle"}, true)
	_sim.advanced.emit(sim.steps)
	orders.pick({"kind": "shield", "id": 2, "x": 12000, "y": 12000})
	_check("Press Repair shield" in _text("Notice"), "a damaged shield says what it needs: " + _text("Notice"))
	orders.repair_shield()
	_check(sim.command.get("type") == "repair_shield" and sim.command.shield == 2 and sim.command.crew == 3, "the free crew repairs the chosen shield: %s" % sim.command)
	_check(orders.choice == Orders.Choice.NOTHING and hud.notice.is_visible_in_tree() and "Rook goes" in _text("Notice"), "the next tap does not move it: " + _text("Notice"))
	sim.command = {}
	orders.repair_pad()
	_check(sim.command.get("type") == "repair_pad" and sim.command.crew == 3, "one goes to the outpost too: %s" % sim.command)
	sim.state.crews[2].task = "gather"
	sim.command = {}
	_sim.advanced.emit(sim.steps)
	orders.repair_shield()
	_check(sim.command.is_empty() and _text("Notice") == tr("screen.crew.none_free"), "nobody is called away from work: " + _text("Notice"))
	sim.state.crews[1].task = "shelter"
	sim.state.phase = "warning"
	_sim.advanced.emit(sim.steps)
	orders.repair_shield()
	_check(sim.command.get("crew") == 2, "in a warning a repair calls a crew out of the shelter: %s" % sim.command)
	sim.command = {}
	sim.state.crews[1].task = "shelter"
	sim.phase_ends = sim.steps + 9 * orders.steps_per_second
	_sim.advanced.emit(sim.steps)
	orders.repair_shield()
	_check(sim.command.is_empty() and _text("Notice") == tr("screen.crew.stay_in.warning"), "but not in its last seconds: " + _text("Notice"))
	sim.phase_ends = 0
	_sim.advanced.emit(sim.steps)
	orders.gather()
	_check(sim.command.is_empty() and _text("Notice") == tr("screen.crew.stay_in.warning"), "gathering never does: " + _text("Notice"))
	sim.state.phase = "fall"
	_sim.advanced.emit(sim.steps)
	orders.repair_shield()
	_check(sim.command.is_empty() and _text("Notice") == tr("screen.crew.stay_in"), "nor does a repair while slag lands: " + _text("Notice"))
	sim.state.phase = "salvage"
	_sim.advanced.emit(sim.steps)
	orders.repair_shield()
	_check(sim.command.get("crew") == 2, "but after the fall: %s" % sim.command)


func test_gather_finds_slag_and_a_crew() -> void:
	var sim := _new_paused_run()
	var gather := _control("Gather") as Button
	var steady := {"size": 1, "metal": 20, "rare_metal": 0, "heat": 0, "heat_percent": 0, "cools_at_step": null, "rare_metal_after_cooling": 0}
	var hot := {"rare_metal": 9, "heat": 3, "heat_percent": 81, "cools_at_step": sim.steps + 300, "rare_metal_after_cooling": 3}
	sim.state.phase = "salvage"
	sim.state.piles = [steady.merged({"id": 1, "x": 8100, "y": 8000}), steady.merged({"id": 2, "x": 9000, "y": 8000}).merged(hot, true),
			steady.merged({"id": 3, "x": 11000, "y": 8000}).merged(hot, true).merged({"rare_metal": 18}, true),
			steady.merged({"id": 4, "x": 16000, "y": 16000}).merged(hot, true).merged({"rare_metal": 27}, true)]
	for crew: Dictionary in sim.state.crews:
		crew.merge({"x": 8000, "y": 8000, "target_x": 8000, "target_y": 8000, "task": "shelter"}, true)
	sim.state["charges"] = {"goods": "powder", "goods_each": 5, "gather_times": 4, "least_rare_metal": 10, "kept_for_guns": 0, "crews": [1]}
	sim.state["chains"] = {"pad": [], "works": [], "belts": [], "deposits": []}
	sim.state.crews[0].task = "repair_pad"
	sim.state.crews[2].x = 7000
	_sim.advanced.emit(sim.steps)
	await _tap(_centre("Gather"))
	_check(sim.command.get("type") == "gather" and sim.command.pile == 3 and sim.command.crew == 2,
			"the closest free crew goes for the most that it reaches in time: %s" % sim.command)
	_check(hud.notice.is_visible_in_tree() and "Ember" in _text("Notice") and "◆18" in _text("Notice"), "which it says: " + _text("Notice"))
	sim.state.crews[1].merge({"task": "gather", "target_x": 11000}, true)
	_sim.advanced.emit(sim.steps)
	orders.toggle_crew(1)
	orders.gather()
	_check(sim.command.pile == 2 and sim.command.crew == 1, "the chosen crew goes where nobody is yet: %s" % sim.command)
	_check("×" not in _text("Notice"), "too little for its charge: " + _text("Notice"))
	sim.state.crews[2].task = "gather"
	sim.state.crews[1].target_x = 9000
	_sim.advanced.emit(sim.steps)
	orders.clear()
	orders.gather()
	_check(sim.command.crew == 1 and sim.command.pile == 3 and "4×" in _text("Notice"), "a repair can wait, and the charge is told of: " + _text("Notice"))
	sim.command = {}
	sim.state.piles = [sim.state.piles[0]]
	_sim.advanced.emit(sim.steps)
	orders.gather()
	_check(sim.command.is_empty() and _text("Notice") == tr("screen.crew.none_free"), "but not for metal that keeps")
	sim.state.crews[0].task = "idle"
	_sim.advanced.emit(sim.steps)
	orders.gather()
	_check(sim.command.get("pile") == 1 and not gather.disabled, "which a free crew gets: %s" % sim.command)
	sim.state.piles = []
	_sim.advanced.emit(sim.steps)
	_check(gather.disabled and gather.get_meta(&"why") == tr("screen.order.nothing_to_gather"), "without slag, it says so")


func test_idle_crews_are_marked_and_found() -> void:
	var sim := _new_paused_run()
	sim.state.phase = "calm"
	sim.state.metal = 0
	sim.state.crews[0].merge({"task": "idle", "x": 15000, "y": 15000, "target_x": 15000, "target_y": 15000}, true)
	sim.state.crews[1].task = "gather"
	sim.state.crews[2].task = "gather"
	sim.state.piles = [{"id": 1, "x": 9000, "y": 9000, "size": 1, "metal": 21, "rare_metal": 0, "heat": 0, "heat_percent": 0,
			"cools_at_step": null, "rare_metal_after_cooling": 0}]
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	var mark := func(crew: int) -> bool: return (_control("Crew%d" % crew).get_node("Idle") as Control).visible
	_check(mark.call(1) and not mark.call(2), "only the one that waits is marked")
	_sim.event_received.emit({"type": "order_refused", "step": 1, "reason": "not_enough_metal"})
	_check(_text("Notice") == "Not enough metal. Flint is idle. 21 metal lies outside.", "and who could fetch some: " + _text("Notice"))
	await _press_key(KEY_1)
	_check(orders.chosen_crew() == 1 and _camera.looking_at().distance_to(Ground.to_world(15000, 15000)) < 60.0, "its key finds it, as its button does: %s" % _camera.looking_at())
	var seen := _camera.looking_at()
	(_control("Crew2") as Button).pressed.emit()
	_check(_camera.looking_at() == seen, "a crew at work moves nothing")
	sim.state.phase = "warning"
	_sim.advanced.emit(sim.steps)
	_check(not mark.call(1), "in a warning there is no time to work")


func test_the_second_crew_repairs_another_shield() -> void:
	var sim := _new_paused_run()
	var first: Dictionary = sim.state.shields[0]
	first.merge({"health": 40}, true)
	sim.state.shields = [first, first.merged({"id": 2, "x": first.x + 3000, "health": 70}, true)]
	sim.state.crews[0].merge({"task": "repair_shield", "target_x": first.x, "target_y": first.y}, true)
	sim.state.crews[1].merge({"x": first.x, "y": first.y}, true)
	_sim.advanced.emit(sim.steps)
	orders.toggle_crew(2)
	orders.repair_shield()
	_check(sim.command.type == "repair_shield" and sim.command.shield == 2, "it takes the one that nobody repairs: %s" % sim.command)
	sim.state.shields[1].health = sim.state.shields[1].max_health
	_sim.advanced.emit(sim.steps)
	if orders.chosen_crew() != 2:
		orders.toggle_crew(2)
	orders.repair_shield()
	_check(sim.command.shield == 1, "or helps, if there is no other: %s" % sim.command)
	sim.state.shields.resize(1)
