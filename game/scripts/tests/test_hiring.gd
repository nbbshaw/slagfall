extends "screen_test.gd"
## Hiring crews and feeding them, a row of many crews, and one order for several of them.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360), Vector2i(890, 400), Vector2i(1280, 720)]
const NAMES: Array[String] = ["Slate", "Comet", "Drift", "Anchor", "Kite", "Birch", "Moss", "Grit", "Pike"]


class HiringSim:
	extends FakeSim

	## Every order, because one for several crews comes as many.
	var sent: Array[Dictionary] = []
	## A crew that refuses every order.
	var refuses := 0

	func _init() -> void:
		state["hiring"] = {"metal_cost": 60, "rare_metal_cost": 30, "rations": 4, "ration_metal_cost": 10, "keeps_fed": true,
				"rations_per_crew": 1, "eaten_each_calm": 0, "calms_left": null, "calms_left_with_one_more": 4}
		state.metal = 200
		state.rare_metal = 50

	func hire(named: String) -> int:
		var id: int = state.crews.size() + 1
		# A new list, because the real simulation never changes a snapshot it has given.
		state.crews = state.crews + [_crew(1, 8192).merged({"id": id}, true).merged({"name": named, "y": 8192, "target_x": 8192, "target_y": 8192,
				"food": "fed", "food_runs_out": false}, true)]
		return id

	func send(order: Dictionary) -> Array:
		order.erase("step")
		sent.append(order)
		command = order
		if refuses != 0 and order.get("crew", 0) == refuses:
			return [{"type": "order_refused", "step": steps, "reason": "crew_down"}]
		match order.type:
			"hire_crew":
				var id := hire(NAMES[state.crews.size() - 3])
				return [{"type": "crew_hired", "step": steps, "crew": id, "name": state.crews[-1].name, "x": 8192, "y": 8192,
						"metal": 60, "rare_metal": 30}]
			"buy_rations":
				return [{"type": "rations_bought", "step": steps, "amount": order.amount, "metal": 10, "rations": 5}]
			"keep_crews_fed":
				state.hiring = state.hiring.merged({"keeps_fed": order.on}, true)
				return [{"type": "crews_kept_fed", "step": steps, "on": order.on}]
		return super(order)


func test_hidden_while_the_feature_is_off() -> void:
	_new_paused_run()
	orders.toggle_crew(1)
	await tree.process_frame
	for button: String in ["Hiring", "AddCrews", "AllCrews"]:
		_check(not _control(button).is_visible_in_tree(), "no %s without hiring" % button)
	orders.adding = true
	orders.toggle_crew(2)
	_check(orders.chosen_crews() == [2], "and one crew at a time")
	orders.adding = false


func test_hire_and_buy_food() -> void:
	var sim := _hiring_run()
	await tree.process_frame
	(_control("Hiring") as Button).pressed.emit()
	_check(_control("HirePanel").is_visible_in_tree(), "the offer says first what a crew costs and eats")
	var words := _panel_words()
	_check("eats 1 ration each calm" in words and "Rations: 4." in words and "last 4 calms" in words, "in words: " + words)
	_check("60 + ◆30" in _text("HireCrew"), "the price is on the button: " + _text("HireCrew"))
	(_control("HireCrew") as Button).pressed.emit()
	_check(sim.sent.is_empty(), "a hasty second press hires nobody")
	await _wait_out()
	(_control("HireCrew") as Button).pressed.emit()
	_check(sim.command == {"type": "hire_crew"}, "Hire crew does")
	_check("Slate has joined" in _notice(), "and says who came: " + _notice())
	_check(_control("Crew4") != null, "the new crew has a button")
	(_control("BuyRation") as Button).pressed.emit()
	_check(sim.command == {"type": "buy_rations", "amount": 1} and "Rations now: 5" in _notice(), "food can be bought: " + _notice())
	(_control("KeepFed") as Button).button_pressed = false
	_check(sim.command == {"type": "keep_crews_fed", "on": false} and "off" in _text("KeepFed"), "or not by itself: " + _text("KeepFed"))
	sim.state.metal = 5
	_show(sim)
	_check((_control("HireCrew") as Button).disabled and (_control("BuyRation") as Button).disabled, "grey while they cannot be paid")
	sim.state.phase = "warning"
	_show(sim)
	await tree.process_frame
	_check(not _control("HirePanel").visible and not _control("Hiring").visible, "nobody is hired outside calm")
	_check(orders.choice == Orders.Choice.NOTHING, "and the offer is closed")


func test_hunger_is_told() -> void:
	var sim := _hiring_run()
	for index in 2:
		sim.hire(NAMES[index])
	_show(sim)
	_event({"type": "food_runs_out", "crew": 4})
	_check("Slate gets no food at the next calm" in _notice(), "a calm ahead: " + _notice())
	_event({"type": "food_runs_out", "crew": 5})
	_check("Slate" in _notice() and "Comet get no food" in _notice(), "in one message for all: " + _notice())
	_event({"type": "crew_food_changed", "crew": 4, "food": "hungry"})
	_check("half speed" in _notice() and "Comet" not in _notice(), "then that it works slowly: " + _notice())
	sim.state.crews[3].food = "hungry"
	sim.state.crews[4].food_runs_out = true
	_show(sim)
	_check("No food" in _text("Crew4") and view._crews[4].number.note == "No food", "its button and badge say so: " + _text("Crew4"))
	hud.targets.open()
	await tree.process_frame
	_check(_list_has("Went without food") and _list_has("unless you buy rations"), "and so does the list")
	hud.targets.close()
	_event({"type": "crew_food_changed", "crew": 4, "food": "resting"})
	_check("rests in the shelter" in _notice(), "a second time it rests: " + _notice())
	_event({"type": "crew_food_changed", "crew": 4, "food": "fed"})
	_check("has eaten" in _notice(), "until it eats: " + _notice())
	_event({"type": "rations_bought", "amount": 2, "metal": 20, "rations": 2})
	_check("has eaten" in _notice(), "what the outpost buys by itself puts no message away")


func test_one_order_for_several() -> void:
	var sim := _hiring_run()
	sim.hire("Slate")
	_show(sim)
	_press("Crew1")
	await _show_crew_orders()
	_check(_control("AddCrews").is_visible_in_tree() and _control("AllCrews").is_visible_in_tree(), "a chosen crew can be joined by more")
	(_control("AddCrews") as Button).button_pressed = true
	_press("Crew2")
	_press("Crew4")
	_check(orders.chosen_crews() == [1, 2, 4], "crews join: %s" % [orders.chosen_crews()])
	_check(_pressed("Crew1") and _pressed("Crew2") and not _pressed("Crew3") and _pressed("Crew4"), "their buttons show it")
	_check(view._crews[2].ring.visible and not view._crews[3].ring.visible, "and the map")
	_check("Slate" in _notice(), "and the message names them: " + _notice())
	_press("Crew2")
	_check(orders.chosen_crews() == [1, 4], "a second press takes one out")
	orders.pick({"kind": "pile", "id": 4, "x": 6000, "y": 6000})
	_check(sim.sent == [{"type": "gather", "pile": 4, "crew": 1}, {"type": "gather", "pile": 4, "crew": 4}],
			"one order for each: %s" % [sim.sent])
	_check(not orders.adding and orders.choice == Orders.Choice.NOTHING, "the order lets go of them all")
	_press("Crew1")
	_check(orders.chosen_crews() == [1], "a press chooses one alone again: %s" % [orders.chosen_crews()])
	(_control("AddCrews") as Button).button_pressed = true
	_press("Crew2")
	_press("Crew4")
	sim.refuses = 2
	orders.pick({"kind": "pile", "id": 4, "x": 6000, "y": 6000})
	_check(orders.chosen_crews() == [2], "one that refuses stays chosen, the others go: %s" % [orders.chosen_crews()])
	sim.refuses = 0
	orders.pick({"kind": "pile", "id": 4, "x": 6000, "y": 6000})
	_check(orders.choice == Orders.Choice.NOTHING and sim.command.crew == 2, "until it takes one")
	_press("Crew1")
	(_control("AddCrews") as Button).button_pressed = true
	_press("Crew1")
	_check(orders.choice == Orders.Choice.NOTHING and not orders.adding, "taking out the last one lets go")


func test_all_crews() -> void:
	var sim := _hiring_run()
	sim.hire("Slate")
	sim.state.crews[1].health = 0
	sim.state.crews[3].food = "resting"
	_show(sim)
	_press("Crew1")
	(_control("AddCrews") as Button).button_pressed = true
	_press("Crew2")
	_check(orders.chosen_crews() == [1] and "down" in _notice(), "one that is down cannot join: " + _notice())
	_press("Crew4")
	_check(orders.chosen_crews() == [1] and "food" in _notice(), "nor one that rests: " + _notice())
	_press("AllCrews")
	_check(orders.chosen_crews() == [1, 3], "All takes those that can work: %s" % [orders.chosen_crews()])
	orders.shelter()
	_check(sim.sent.size() == 2, "all go to the shelter")
	_press("Crew1")
	_press("AllCrews")
	sim.state.crews[0].health = 0
	_show(sim)
	_check(orders.chosen_crews() == [3], "one that goes down is let go: %s" % [orders.chosen_crews()])
	sim.state.crews[2].health = 0
	_show(sim)
	_check(orders.chosen_crews() == [3], "the last one stays, to be treated")


func test_all_crews_from_one_that_is_down() -> void:
	var sim := _hiring_run()
	sim.state.crews[0].health = 0
	_show(sim)
	_press("Crew1")
	(_control("AddCrews") as Button).button_pressed = true
	_press("AllCrews")
	_check(orders.chosen_crews() == [2, 3] and not orders.chosen_crew_is_down(), "it is left out: %s" % [orders.chosen_crews()])
	_check(_control("Shelter").visible, "and the orders show at once")


func test_tap_on_a_chosen_crew() -> void:
	var sim := _hiring_run()
	_press("Crew1")
	(_control("AddCrews") as Button).button_pressed = true
	_press("Crew3")
	orders.crew_at_badge = func(_at: Vector2) -> int: return 0
	orders.tap(Ground.to_world(sim.state.crews[2].x, sim.state.crews[2].y), _camera.unproject_position)
	_check(orders.chosen_crews() == [1] and sim.sent.is_empty(), "a tap on its people takes it out too: %s" % [orders.chosen_crews()])


func test_names_as_a_list() -> void:
	_check(Orders.names_of(["A"]) == "A" and Orders.names_of(["A", "B"]) == "A and B", "one or two names")
	_check(Orders.names_of(["A", "B", "C", "D"]) == "A, B, C and D", "up to four: " + Orders.names_of(["A", "B", "C", "D"]))
	_check(Orders.names_of(["A", "B", "C", "D", "E"]) == "5 crews", "more are counted")


func test_orders_for_one() -> void:
	var sim := _hiring_run()
	_press("Crew2")
	(_control("AddCrews") as Button).button_pressed = true
	_press("Crew3")
	screen._on_command_given({"type": "take_truck", "crew": 2, "truck": 1})
	_check(sim.sent.size() == 1 and "Only" in _notice(), "only one crew drives a truck, and that is said: " + _notice())
	screen._on_command_given({"type": "build_shield", "x": 1, "y": 1})
	_check(sim.sent.size() == 2, "what needs no crew is ordered once")


func test_shift_adds() -> void:
	var sim := _hiring_run()
	await _press_key(KEY_1)
	await _hold_shift(true)
	await _press_key(KEY_3)
	await _hold_shift(false)
	_check(orders.chosen_crews() == [1, 3], "Shift and a number adds a crew: %s" % [orders.chosen_crews()])
	await _press_key(KEY_2)
	_check(orders.chosen_crews() == [2], "without Shift it takes their place")
	_check(sim.sent.is_empty(), "nothing is ordered by that")
	await _hold_shift(true)
	await _click_badge(3)
	_check(orders.chosen_crews() == [2, 3], "Shift and a click on a badge adds a crew: %s" % [orders.chosen_crews()])
	await _click_badge(3)
	await _hold_shift(false)
	_check(orders.chosen_crews() == [2], "and takes it out again: %s" % [orders.chosen_crews()])
	_check(sim.sent.is_empty(), "without an order: %s" % [sim.sent])


func test_crews_stand_apart() -> void:
	var sim := _hiring_run()
	for index in 9:
		sim.hire(NAMES[index])
	_show(sim)
	var places := {}
	for id in range(4, 13):
		places[view._crews[id].figure().position] = true
	_check(places.size() == 9, "crews in one place stand side by side: %s" % places.size())
	_check(view._crews[1].figure().position == Vector3.ZERO, "one alone stands where it is")
	for crew: Dictionary in sim.state.crews:
		crew.merge({"x": 8192, "y": 8192, "target_x": 8192, "target_y": 8192, "task": "shelter"}, true)
	_show(sim)
	places.clear()
	for id in range(1, 13):
		places[view._crews[id].number.home] = true
	_check(places.size() == 12, "and so do their numbers in the shelter: %s" % places.size())


func test_many_crews_fit() -> void:
	var sim := _hiring_run()
	for index in 9:
		sim.hire(NAMES[index])
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			tree.root.size = size
			_show(sim)
			orders.clear()
			_press("Crew1")
			(_control("AddCrews") as Button).button_pressed = true
			for frame in 4:
				await tree.process_frame
			var room := tree.root.get_visible_rect().size
			for id in range(1, 13):
				var rect := _control("Crew%d" % id).get_global_rect()
				_check(rect.size.x >= 48 and rect.size.y >= 48, "crew %d at %s, %s: finger sized" % [id, size, factor])
				_check(rect.position.x >= 0 and rect.end.x <= room.x, "crew %d at %s, %s: on screen" % [id, size, factor])
			if factor == 1.0:
				var height := 0.0
				for id in range(1, 13):
					height = maxf(height, absf(_control("Crew%d" % id).global_position.y - _control("Crew1").global_position.y) + _control("Crew1").size.y)
				_check(height <= room.y * 0.3, "the crews at %s leave room for the map: %s" % [size, height])
			orders.clear()
			orders.place_with(_feature(), "")
			for frame in 4:
				await tree.process_frame
			for part: String in ["HireCrew", "BuyRation", "KeepFed"]:
				var rect := _control(part).get_global_rect()
				_check(rect.position.x >= 0 and rect.end.x <= room.x and rect.size.y >= 48, "%s at %s, %s" % [part, size, factor])
	TextSize.apply(tree, 1.0)


func _hiring_run() -> HiringSim:
	_sim.make_sim = func() -> Object: return HiringSim.new()
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	(_sim._sim as HiringSim).sent.clear()
	return _sim._sim


func _show(sim: FakeSim) -> void:
	sim.steps += 1
	_sim.advanced.emit(sim.steps)


func _press(button: String) -> void:
	(_control(button) as Button).pressed.emit()


func _event(event: Dictionary) -> void:
	_sim.event_received.emit(event.merged({"step": 1}))


func _hold_shift(on: bool) -> void:
	var event := InputEventKey.new()
	event.physical_keycode = KEY_SHIFT
	event.keycode = KEY_SHIFT
	event.pressed = on
	await _send(event)


## The middle of a crew's badge, as crew_at_badge finds it.
func _click_badge(id: int) -> void:
	await tree.process_frame
	var badge := view._crews[id].number
	var at := badge._rect_on_screen(_camera).get_center()
	_check(view.crew_at_badge(at) == id, "the badge of %d is there" % id)
	await _click(at)


func _feature() -> HiringFeature:
	return screen.find_children("*", "HiringFeature", true, false)[0]


func _panel_words() -> String:
	return (_control("HirePanel").find_child("PlacingWords", true, false) as Label).text


func _wait_out() -> void:
	# The same clock as the button's, because a timer can run ahead of it after a slow frame.
	var until := Time.get_ticks_msec() + HiringFeature.TOO_SOON + 100
	while Time.get_ticks_msec() < until:
		await tree.process_frame


func _notice() -> String:
	return hud.notice.find_children("*", "Label", true, false).reduce(
			func(all: String, label: Label) -> String: return all + label.text, "")


func _list_has(words: String) -> bool:
	return hud.targets.find_children("*", "Button", true, false).any(
			func(row: Button) -> bool: return words in row.text)
