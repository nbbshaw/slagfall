extends "screen_test.gd"
## What taps and buttons order the simulation to do.


func test_crew_orders() -> void:
	var sim := _new_paused_run()
	await tree.process_frame
	await _tap(_on_screen(12000, 12000))
	_check("Choose a crew" in _text("Notice"), "a tap with no crew chosen says what to do")
	_check(not _control("Shelter").is_visible_in_tree(), "crew orders need a chosen crew")

	await _tap(_centre("Crew2"))
	_check(_pressed("Crew2"), "a crew's button chooses it")
	await _tap(_on_screen(12000, 12000))
	_check(sim.command.type == "move_crew" and sim.command.crew == 2, "a tap on ground sends the chosen crew")
	_check(absi(sim.command.x - 12000) < 30 and absi(sim.command.y - 12000) < 30, "the crew goes where the tap was")
	_check(view._crews[2]._goal.visible, "the order shows on the map, even while paused")
	_check(not view._crews[1]._goal.visible, "only the chosen crew is sent")
	_check(not screen.get_node("Ground/Marker").visible, "an order takes away the tile marker")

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
	await _tap(_centre("RepairPad"))
	_check(sim.command.type == "repair_pad" and sim.command.crew == 2, "a button repairs the pad")
	await _tap(_centre("Shelter"))
	_check(sim.command.type == "shelter_crew", "a button shelters")

	await _tap(_centre("RepairShield"))
	_check(sim.command.type == "repair_shield", "a button repairs the closest damaged shield")
	sim.state.shields[0].y = 8192
	await _tap(_on_screen(8192, 8192))
	_check(sim.command.type == "shelter_crew", "a tap on the pad shelters, even with a shield on it")

	await _tap(_on_screen(10000, 9500))
	_check(orders.chosen_crew() == 3, "touching another crew chooses it instead")
	await _tap(_on_screen(10000, 9500) + Vector2(24, 0))
	_check(sim.command.type == "move_crew" and sim.command.crew == 3, "a chosen crew can be sent a short way")
	await _tap(_centre("Crew3"))
	_check(not _pressed("Crew3"), "a chosen crew's button lets it go")


func test_shield_orders() -> void:
	var sim := _new_paused_run()
	await tree.process_frame
	await _tap(_centre("BuildShield"))
	_check(_pressed("BuildShield"), "the shield button waits for a place")
	await _tap(_centre("BuildShield"))
	orders.toggle_crew(1)
	for frame in 2:
		await tree.process_frame
	var place := _centre("BuildShield")
	await _tap(place)
	for frame in 2:
		await tree.process_frame
	await _tap(place)
	_check(orders.choice == Orders.Choice.NOTHING, "a second tap in the same place puts the shield away")
	await _tap(place)
	await _tap(_on_screen(8192, 8192))
	_check(sim.command.type == "build_shield", "the next tap builds, even on the pad")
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
	await _tap(_centre("BuildShield"))
	await _tap(_centre("More"))
	await _tap(_on_screen(12000, 12000))
	_check(sim.command.is_empty(), "opening More puts away a new shield")
	await _tap(_centre("More"))
	await tree.process_frame
	await _tap(_on_screen(8192, 6000))
	await _tap(_on_screen(12000, 12000))
	_check(sim.command.type == "move_shield" and sim.command.shield == 1, "the next tap moves it")
	_check(orders.choice == Orders.Choice.NOTHING, "one choice moves a shield once")

	sim.refusal = "not_enough_metal"
	await _tap(_centre("BuildShield"))
	await _tap(_on_screen(12000, 12000))
	_check("Not enough metal" in _text("Notice"), "a refused order says why")


func test_treatment() -> void:
	var sim := _new_paused_run()
	await tree.process_frame
	await _tap(_on_screen(6000, 6000))
	_check("17 rare metal. Only 11 rare in 10 seconds" in _text("Notice"), "metal says what cooling will take")
	orders.toggle_crew(1)
	_check(not _control("Treat").visible and _control("Shelter").visible, "a healthy crew takes orders")
	sim.state.crews[0].health = 0
	_sim.advanced.emit(sim.steps)
	_check(not _control("Treat").visible and not _control("Shelter").visible, "a crew that is down takes no orders")
	orders.clear()
	orders.toggle_crew(1)
	_check("once it is calm" in _text("Notice"), "it says when treatment must wait")
	sim.state.crews[0].can_be_treated = true
	_sim.advanced.emit(sim.steps)
	_sim.event_received.emit({"type": "crew_awaits_treatment", "step": 1, "crew": 1, "x": 0, "y": 0, "rare_metal_cost": 5})
	_check("Anvil is down" in _text("Notice") and "5 rare" in _text("Notice"), "calm says who needs treatment, and the price")
	_sim.event_received.emit({"type": "crew_awaits_treatment", "step": 1, "crew": 2, "x": 0, "y": 0, "rare_metal_cost": 5})
	_check("Anvil and Bellows are down" in _text("Notice"), "it names every crew that is down")
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "calm", "fall": 2, "ends_at_step": 9})
	_sim.event_received.emit({"type": "crew_awaits_treatment", "step": 1, "crew": 2, "x": 0, "y": 0, "rare_metal_cost": 5})
	_check("Bellows is down" in _text("Notice"), "the next calm starts a new list")
	_check(_control("Treat").visible, "a crew that can be treated has a button for it")
	_check("5 rare" in _text("Treat"), "the button shows the price")
	await tree.process_frame
	await _tap(_centre("Treat"))
	_check(sim.command.type == "treat_crew" and sim.command.crew == 1, "the button orders treatment, not %s" % sim.command)
	sim.refusal = "not_enough_rare_metal"
	await _tap(_centre("Treat"))
	_check("Not enough rare metal" in _text("Notice"), "a refused treatment says why")
	sim.state.outcome = "survived"
	_sim.advanced.emit(sim.steps)
	orders.clear()
	orders.toggle_crew(1)
	_check("run is over" in _text("Notice"), "a finished run promises no treatment")
