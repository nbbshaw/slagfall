extends "screen_test.gd"
## Orders for supplies, a level paid partly with powder, relief crews and the cheap first line.

class SupplySim:
	extends FakeSim

	func _init() -> void:
		state["levels"] = {"level": 2, "top_level": 3, "next": {"metal_cost": 90, "rare_metal_cost": 30,
				"with_goods": {"metal_cost": 45, "goods": "powder", "goods_cost": 15}}, "specialists": [
				{"specialist": "gatherer", "gather_percent": 200, "build_percent": 50},
				{"specialist": "builder", "gather_percent": 50, "build_percent": 200}]}
		state["supply_orders"] = {"goods": "powder", "count": 15, "metal": 60, "first_fall": 2, "refused": null, "guns_need": 0,
				"shield": {"metal_cost": 50, "rare_metal_saved": 30, "refused": null}}
		state["chains"] = {"pad": [], "works": [], "belts": [], "deposits": [], "makes": []}
		state.fall = 2
		state.metal = 60
		state.rare_metal = 50
		hold(20)

	func hold(powder: int) -> void:
		state.chains.pad = [{"goods": "powder", "count": powder, "holds": 20}]
		refuse("not_enough_goods" if powder < 15 else null)

	func refuse(reason: Variant) -> void:
		state.supply_orders.refused = reason
		state.supply_orders.shield.refused = reason

	func send(order: Dictionary) -> Array:
		if order.type == "order_shield":
			command = order
			hold(5)
			refuse("one_order_a_fall")
			var place := {"step": steps, "x": order.x, "y": order.y, "shield": 2}
			return [{"type": "shield_placed", "ready_at_step": steps + 150}.merged(place),
					{"type": "shield_ordered", "goods": "powder", "count": 15, "metal": 50, "rare_metal_saved": 30}.merged(place)]
		if order.type != "fill_supply_order":
			return super(order)
		command = order
		hold(5)
		refuse("one_order_a_fall")
		var at := {"step": steps, "x": 8192, "y": 8192}
		var filled := {"type": "supply_order_filled", "reward": order.reward, "goods": "powder", "count": 15, "metal": 0}.merged(at)
		if order.reward == "metal":
			state.metal += 60
			filled.metal = 60
			return [filled]
		relief()
		return [filled, {"type": "relief_arrived", "crew": 4, "name": "Willow"}.merged(at)]

	func relief(stage := "here") -> void:
		state.crews = state.crews.filter(func(crew: Dictionary) -> bool: return not crew.has("relief")) + [
				_crew(1, 8192).merged({"id": 4, "name": "Willow", "relief": stage, "y": 9500}, true)]


func _supply_run() -> SupplySim:
	var sim := SupplySim.new()
	_sim.make_sim = func() -> Object: return sim
	_sim.start(1)
	# Begun, so that an order does not end the pause.
	_sim.set_paused(false)
	_sim.set_paused(true)
	hud.notice.hide()
	return sim


func _frames(count := 4) -> void:
	for frame in count:
		await tree.process_frame


func _show(sim: SupplySim) -> void:
	_sim.advanced.emit(sim.steps)
	await _frames()


func _levels() -> LevelsFeature:
	return screen.find_children("*", "LevelsFeature", true, false)[0]


func _open() -> void:
	await _tap(_on_screen(8192, 8192))
	await _frames()


## As if the player had taken a moment to read.
func _wait() -> void:
	_levels()._picked_at -= LevelsFeature.TOO_SOON


func _words() -> String:
	return (_control("LevelPanel").find_child("PlacingWords") as Label).text


func _is_grey(button: String) -> bool:
	return (_control(button) as Button).disabled


func test_a_run_without_them_shows_nothing() -> void:
	_new_paused_run()
	await _frames()
	await _open()
	_check(not _control("LevelPanel").visible and not _control("OrderMetal").is_visible_in_tree(), "nothing shows without them")


func test_both_prices_of_a_level() -> void:
	var sim := _supply_run()
	await _frames()
	await _open()
	_check("90" in _text("BuyLevel") and "30" in _text("BuyLevel"), "the full price: " + _text("BuyLevel"))
	_check("45" in _text("BuyLevelWithGoods") and "30" in _text("BuyLevelWithGoods") and "15 powder" in _text("BuyLevelWithGoods"),
			"beside it the one with powder: " + _text("BuyLevelWithGoods"))
	_check("15 powder can bring 60 metal, a relief crew or the rare metal of a shield instead" in _words(), "and what the powder buys instead: " + _words())
	await _tap(_centre("PickBuilder"))
	_check(_is_grey("BuyLevel") and not _is_grey("BuyLevelWithGoods"), "60 metal pay only the price with powder")
	await _tap(_centre("BuyLevelWithGoods"))
	_check(sim.command.is_empty(), "a hasty press pays nothing")
	_wait()
	await _tap(_centre("BuyLevelWithGoods"))
	_check(sim.command.merged({"step": 0}, true) == {"type": "buy_level", "specialist": "builder", "pay": "goods", "step": 0}, "the button orders it: %s" % sim.command)
	sim.command = {}
	sim.hold(9)
	await _show(sim)
	_check("9/15 powder" in _text("BuyLevelWithGoods") and _is_grey("BuyLevelWithGoods"), "too little powder shows: " + _text("BuyLevelWithGoods"))
	await _tap(_centre("BuyLevelWithGoods"))
	_check(sim.command.is_empty() and "The outpost has 9" in _text("Notice"), "and a press says why: " + _text("Notice"))
	sim.state.metal = 100
	await _show(sim)
	_wait()
	await _tap(_centre("BuyLevel"))
	_check(sim.command.merged({"step": 0}, true) == {"type": "buy_level", "specialist": "builder", "step": 0}, "metal alone still pays: %s" % sim.command)


func test_an_order_for_metal() -> void:
	var sim := _supply_run()
	await _frames()
	await _open()
	_levels()._picked_at = Time.get_ticks_msec()
	await _tap(_centre("OrderMetal"))
	_check(sim.command.is_empty(), "a double tap on the outpost sends nothing")
	_wait()
	await _tap(_centre("OrderMetal"))
	_check(sim.command.merged({"step": 0}, true) == {"type": "fill_supply_order", "reward": "metal", "step": 0}, "the button orders it: %s" % sim.command)
	await _frames()
	_check(_text("Notice") == "Sent 15 powder. 60 metal is here.", "a message tells of it: " + _text("Notice"))
	_check(_is_grey("OrderMetal") and _is_grey("OrderRelief") and "is filled" in _words(), "there is one order a calm: " + _words())


func test_an_order_for_a_relief_crew() -> void:
	var sim := _supply_run()
	await _frames()
	await _open()
	_wait()
	await _tap(_centre("OrderRelief"))
	_check(sim.command.merged({"step": 0}, true) == {"type": "fill_supply_order", "reward": "relief_crew", "step": 0}, "the button orders it: %s" % sim.command)
	await _frames()
	_check("Willow is here" in _text("Notice"), "a message tells who came: " + _text("Notice"))
	var mark := _control("Crew4").get_node("Job") as TextureRect
	_check(mark.visible and mark.texture == JobMark.picture("relief"), "its button has a mark of its own")
	_check(view._crews[4].number.job == "relief" and view._crews[4].number.note == "Relief", "and so has its badge, with the word")
	_check(not (_control("Crew1").get_node("Job") as TextureRect).visible, "the others have none")
	_check("relief crew" in _control("Crew4").accessibility_name, "a screen reader says it: " + _control("Crew4").accessibility_name)


func test_an_order_for_a_shield() -> void:
	var sim := _supply_run()
	await _frames()
	await _open()
	_check(_text("OrderShield") == "Shield, saves ◆30\n50 + 15 powder", "the button says what it saves and takes: " + _text("OrderShield"))
	_wait()
	await _tap(_centre("OrderShield"))
	await _frames()
	_check(sim.command.is_empty() and orders.choice == Orders.Choice.NEW_SHIELD and not _control("LevelPanel").visible,
			"it pays nothing before the shield has a place")
	var placer: NewShieldFeature = orders.shield_placer
	await _tap(_on_screen(9000, 8192))
	await _frames()
	_check(_text("BuildShieldHere") == "Build here\n50 + 15 powder" and not _is_grey("BuildShieldHere"), "the place shows the same price: " + _text("BuildShieldHere"))
	var spot := placer.spot
	await _tap(_centre("BuildShieldHere"))
	_check(sim.command.type == "order_shield" and sim.command.x == spot.x and sim.command.y == spot.y, "only the button there sends the order: %s" % sim.command)
	await _frames()
	_check("saved 30 rare metal" in _text("Notice") and orders.choice == Orders.Choice.NOTHING, "a message tells of it: " + _text("Notice"))
	# The usual way has its own price again.
	orders.toggle_new_shield()
	await _frames()
	_check("powder" not in _text("BuildShieldHere") and "◆" in _text("BuildShieldHere"), "the usual way costs rare metal: " + _text("BuildShieldHere"))


func test_when_a_shield_helps_most() -> void:
	var sim := _supply_run()
	sim.state.fall = 4
	await _show(sim)
	await _open()
	_check("more slag" not in _words(), "nothing on a map without heavy falls: " + _words())
	sim.state.merge({"last_fall": 12, "length": {"kind": "hard", "falls": 12, "heavy_from": 10}}, true)
	await _show(sim)
	_check("From fall 10 on, more slag comes." in _words(), "it says when to spend powder on a shield: " + _words())
	sim.state.fall = 10
	await _show(sim)
	_check("From fall 10 on" in _words(), "also in the calm just before")
	sim.state.fall = 11
	await _show(sim)
	_check("From fall 10 on" not in _words(), "but not once they have begun: " + _words())


func test_why_no_shield_can_be_ordered() -> void:
	var sim := _supply_run()
	sim.state.metal = 20
	sim.state.supply_orders.shield.refused = "not_enough_metal"
	await _show(sim)
	await _open()
	_wait()
	_check(_is_grey("OrderShield") and not _is_grey("OrderMetal"), "without the metal only this one is greyed out")
	await _tap(_centre("OrderShield"))
	_check("You lack 30 metal" in _text("Notice") and orders.choice != Orders.Choice.NEW_SHIELD, "a press says why: " + _text("Notice"))
	sim.state.supply_orders.shield.refused = "no_rare_metal_to_save"
	await _show(sim)
	await _tap(_centre("OrderShield"))
	_check("needs no rare metal anyway" in _text("Notice"), "also when nothing would be saved: " + _text("Notice"))
	# The calm ends while the player looks for a place.
	sim.hold(20)
	await _show(sim)
	await _tap(_centre("OrderShield"))
	await _tap(_on_screen(9000, 8192))
	sim.refuse("not_calm")
	await _show(sim)
	_check(_is_grey("BuildShieldHere") and tr("screen.refused.not_calm") in (_control("NewShieldPanel").find_child("PlacingWords") as Label).text, "the place says it too")


func test_what_guns_and_mortars_need() -> void:
	var sim := _supply_run()
	sim.state.supply_orders.guns_need = 5
	await _show(sim)
	await _open()
	_check("guns" not in _words() and "15 powder" in _text("OrderMetal"), "enough is left for the guns: " + _words())
	sim.state.supply_orders.guns_need = 12
	sim.state.supply_orders["mortars_need"] = 8
	await _show(sim)
	_check("The guns need 12 powder for the next wave, and this leaves 5." in _words(), "it says what the guns lack: " + _words())
	_check("Mortars have room for 8 more powder." in _words(), "and the mortars: " + _words())
	_check("15 powder" in _text("OrderMetal") and not _is_grey("OrderMetal"), "the button keeps its price, and still works: " + _text("OrderMetal"))
	sim.hold(3)
	await _show(sim)
	_check("guns" not in _words() and "3/15 powder" in _text("OrderRelief"), "without enough powder there is nothing to warn of: " + _words())


func test_orders_without_a_level() -> void:
	var sim := _supply_run()
	sim.state.levels.next = null
	await _show(sim)
	await _open()
	_check(_control("OrderMetal").is_visible_in_tree() and not _control("BuyLevel").visible and not _control("PickBuilder").visible
			and not _control("BuyLevelWithGoods").visible, "at the highest level only the orders are left")
	_check(_words().begins_with("For 15 powder"), "the words are about them: " + _words())
	orders.clear()
	sim.state.erase("levels")
	sim.refuse("too_early")
	await _show(sim)
	await _open()
	_check("before fall 2" in _words() and _is_grey("OrderMetal"), "without levels too, it says when they begin: " + _words())
	sim.state.phase = "warning"
	sim.refuse("not_calm")
	await _show(sim)
	_check(not _control("LevelPanel").visible and _is_grey("LevelUp"), "it closes as the calm ends")


func test_by_key() -> void:
	var sim := _supply_run()
	await _frames()
	await _press_key(KEY_F2)
	await _frames()
	_wait()
	await _press_key(KEY_F9)
	_check(sim.command.is_empty() and _text("Notice") == tr("levels.pick_first"), "a level needs a pick first: " + _text("Notice"))
	await _press_key(KEY_F2)
	_wait()
	await _press_key(KEY_F9)
	_check(sim.command.get("pay") == "goods", "a key pays with powder: %s" % sim.command)
	await _press_key(KEY_F7)
	_check(sim.command.get("reward") == "relief_crew", "a key calls a relief crew: %s" % sim.command)
	sim.hold(20)
	await _show(sim)
	await _press_key(KEY_F6)
	_check(sim.command.get("reward") == "metal", "another sends for metal: %s" % sim.command)
	sim.hold(20)
	await _show(sim)
	await _press_key(KEY_F8)
	_check(orders.choice == Orders.Choice.NEW_SHIELD and orders.shield_with_goods, "the next one looks for a place for a shield")
	orders.clear()
	sim.command = {}
	await _press_key(KEY_F6)
	_check(sim.command.is_empty(), "while the panel is closed, they do nothing")


func test_a_relief_crew_leaves() -> void:
	var sim := _supply_run()
	sim.relief()
	# Somebody who came after it.
	sim.state.crews = sim.state.crews + [sim._crew(1, 8192).merged({"id": 5, "name": "Slate", "y": 9000}, true)]
	sim.state.phase = "salvage"
	await _show(sim)
	_check(view._crews[4].number.note == "", "in the salvage its task matters more")
	var last := _control("Crew5")
	orders.toggle_crew(4)
	hud.notice.hide()
	sim.state.crews[3].relief = "leaves_soon"
	await _say(sim, {"type": "relief_leaves_soon", "crew": 4, "leaves_at_step": sim.steps + 200})
	_check("Willow, the relief crew, leaves in 10 seconds." in _text("Notice"), "a message says that it will leave: " + _text("Notice"))
	_check(view._crews[4].number.note == "Leaves soon", "and so does its badge: " + view._crews[4].number.note)
	hud.notice.hide()
	sim.state.crews[3].relief = "goes_home"
	await _say(sim, {"type": "relief_goes_home", "crew": 4})
	_check("walks home" in _text("Notice"), "then it walks home: " + _text("Notice"))
	hud.notice.hide()
	sim.state.crews = sim.state.crews.filter(func(crew: Dictionary) -> bool: return crew.id != 4)
	await _say(sim, {"type": "relief_left", "crew": 4, "name": "Willow", "down": false})
	_check("has left" in _text("Notice"), "and a message says that it is gone: " + _text("Notice"))
	_check(_control("Crew4") == null and _control("Crew5") == last and last.get_meta("crew") == 5, "the others keep their buttons")
	_check(4 not in view._crews and orders.chosen_crew() == 0, "nothing of it stays")
	hud.notice.hide()
	await _say(sim, {"type": "relief_left", "crew": 4, "name": "Willow", "down": true})
	_check("costs you nothing" in _text("Notice"), "one that was hurt costs nothing: " + _text("Notice"))


func _say(sim: SupplySim, event: Dictionary) -> void:
	_sim.event_received.emit(event.merged({"step": sim.steps, "x": 8192, "y": 8192}))
	await _show(sim)


func test_the_first_price() -> void:
	var kind := {"kind": "sulphur_drill", "width": 2, "depth": 2, "price": {"metal": 20, "rare_metal": 0}}
	_check("20 metal" in BuildingWords.offer(kind) and "later" not in BuildingWords.offer(kind), "a usual price stands alone: " + BuildingWords.offer(kind))
	kind["usual_metal"] = 40
	_check("20 metal, later 40" in BuildingWords.offer(kind), "the first one's price says what comes later: " + BuildingWords.offer(kind))


func test_every_refusal_has_words() -> void:
	for reason: String in ["crew_leaving", "relief_crew", "too_early", "one_order_a_fall", "not_enough_goods", "no_rare_metal_to_save"]:
		_check(PlacingFeature.refusal(reason) != tr("screen.refused.other"), reason + " has words of its own")


func test_it_fits() -> void:
	var sim := _supply_run()
	_six_crews(sim)
	sim.state.supply_orders.guns_need = 12
	sim.state.merge({"last_fall": 12, "length": {"kind": "hard", "falls": 12, "heavy_from": 10}}, true)
	for spec: Array in [[Vector2i(360, 640), 1.0], [Vector2i(640, 360), 1.0], [Vector2i(360, 640), 2.0], [Vector2i(640, 360), 2.0], [Vector2i(1280, 720), 1.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		_sim.advanced.emit(sim.steps)
		_levels().open_at_outpost()
		await _frames(12)
		var is_split: bool = _control("TurnPanel").visible
		_check(is_split == (spec[0].x < 1000), "only a small screen shows one half at a time: %s" % [spec])
		_check_parts(["PickGatherer", "PickBuilder", "BuyLevel", "BuyLevelWithGoods"], spec)
		if is_split:
			_check(not _control("OrderMetal").visible, "the orders wait behind their button")
			(_control("TurnPanel") as Button).pressed.emit()
			await _frames(12)
			_check(not _control("BuyLevel").visible and "The guns need" in _words(), "and then take the place of the level: " + _words())
		_check_parts(["OrderMetal", "OrderRelief", "OrderShield"], spec)
		orders.clear()
	TextSize.apply(tree, 1.0)


func test_six_crews_fit_beside_rigs() -> void:
	var sim := _supply_run()
	_six_crews(sim)
	for spec: Array in [[Vector2i(360, 640), 1.0], [Vector2i(640, 360), 1.0], [Vector2i(360, 640), 2.0], [Vector2i(640, 360), 2.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		_sim.advanced.emit(sim.steps)
		await _frames(12)
		for button: String in ["Crew1", "Crew2", "Crew3", "Crew4", "Crew5", "Crew6", "Rigs"]:
			var rect := _control(button).get_global_rect()
			_check(_control(button).is_visible_in_tree() and Rect2(Vector2.ZERO, spec[0]).encloses(rect) and rect.size.x >= 48.0,
					"%s is whole at %s: %s" % [button, spec, rect])
			var mark := _control(button).get_node_or_null("Job") as TextureRect
			_check(mark == null or not mark.visible or rect.encloses(mark.get_global_rect()), "the mark of %s is inside it at %s" % [button, spec])
	TextSize.apply(tree, 1.0)


func _six_crews(sim: SupplySim) -> void:
	sim.relief()
	for id: int in [5, 6]:
		sim.state.crews = sim.state.crews + [sim._crew(1, 8192).merged({"id": id, "name": "Slate", "specialist": "builder", "y": 9500}, true)]
	sim.state["fighters"] = {"metal_cost": 90, "ready_seconds": 10, "most": 6, "ready_at_steps": [], "max_health": 150, "reach": 512,
			"damage_per_second": 15, "wreck_metal": 30, "all": []}


func _check_parts(parts: Array, spec: Array) -> void:
	for part: String in parts:
		var rect := _control(part).get_global_rect()
		_check(_control(part).is_visible_in_tree() and rect.position.x >= 0.0 and rect.end.x <= spec[0].x and rect.size.y >= 48.0,
				"%s fits across %s: %s" % [part, spec, rect])
	_check(_control("OrderScroll").get_global_rect().encloses(_control(parts[0]).get_global_rect()), "a button is in view at %s" % [spec])
	if spec[1] == 1.0:
		_check(_too_high() <= 0.0, "nothing scrolls at %s with %s: %s too much" % [spec[0], parts[0], _too_high()])


func test_the_other_half_opens_in_view() -> void:
	_supply_run()
	TextSize.apply(tree, 2.0)
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		await _frames(12)
		_levels().open_at_outpost()
		await _frames(30)
		var scroll := _control("OrderScroll") as FitScroll
		for button: String in ["OrderMetal", "PickGatherer"]:
			scroll.scroll_by(5.0)
			await _frames(12)
			(_control("TurnPanel") as Button).pressed.emit()
			await _frames(30)
			_check(scroll.get_global_rect().encloses(_control(button).get_global_rect()), "%s is in view at %s: %s in %s" % [button, size, _control(button).get_global_rect(), scroll.get_global_rect()])
		orders.clear()
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)


func test_a_key_on_a_small_screen_shows_before_it_pays() -> void:
	var sim := _supply_run()
	tree.root.size = Vector2i(640, 360)
	await _frames()
	await _press_key(KEY_F2)
	await _frames()
	_wait()
	await _press_key(KEY_F6)
	_check(sim.command.is_empty() and _control("OrderMetal").is_visible_in_tree(), "the first press shows the orders")
	_wait()
	await _press_key(KEY_F6)
	_check(sim.command.get("reward") == "metal", "and the next one sends: %s" % sim.command)
	orders.clear()
	await _press_key(KEY_F2)
	await _frames()
	_check(_control("BuyLevel").is_visible_in_tree(), "it opens with the level again")
	tree.root.size = Vector2i(1280, 720)
