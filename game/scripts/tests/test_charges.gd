extends "screen_test.gd"
## Sending crews for charges, and seeing who has one and how many there could be.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360)]
const SHOP := Vector2i(10240, 9984)


func test_hidden_while_the_feature_is_off() -> void:
	var sim := _new_paused_run()
	orders.toggle_crew(1)
	_check(not _control("GetCharge").visible and not _control("Goods").visible, "nothing shows without charges")
	sim.command = {}
	await _press_key(KEY_BRACKETRIGHT)
	_check(sim.command.is_empty(), "and the key does nothing")
	sim.state["chains"] = {"deposits": [], "works": [], "belts": [], "pad": [{"goods": "powder", "count": 6, "holds": 20}]}
	_show(sim)
	_check(_text("Goods").trim_suffix(" ›") == "Powder 6/20", "with goods alone, the stores have them: " + _text("Goods"))


func test_send_a_crew() -> void:
	var sim := _charge_run(12)
	_check(_button().disabled and _button().get_meta(&"why") == tr("screen.crew.choose"), "no order before a crew is chosen")
	orders.toggle_crew(1)
	_check(_text("GetCharge") == "Get charge\n5 powder", "the button has the price: " + _text("GetCharge"))
	_press()
	_check(_was_sent(sim, {"type": "fetch_charge", "crew": 1, "building": null}), "it sends the crew to the outpost: %s" % sim.command)
	sim.command = {}
	orders.toggle_crew(1)
	await _press_key(KEY_BRACKETRIGHT)
	_check(_was_sent(sim, {"type": "fetch_charge", "crew": 1, "building": null}), "and so does the key")
	_send_for_one(sim, 1)
	orders.toggle_crew(1)
	_check(_button().disabled and "on its way" in _button().get_meta(&"why"), "one that is on its way needs no order")
	_check("For charge" in _text("Crew1"), "its button says what it does: " + _text("Crew1"))
	sim.state.crews[1].health = 0
	_show(sim)
	orders.toggle_crew(2)
	_check(_button().disabled and _button().get_meta(&"why") == tr("screen.refused.crew_down"), "one that is down cannot go")


func test_what_it_costs() -> void:
	var sim := _charge_run(12)
	await _press_for(sim, {})
	_check(not "goes for a charge" in _notice(), "nothing to say without guns and a drill: " + _notice())
	await _press_for(sim, {"in_ground": 45, "guns_need": 7})
	_check("Flint goes for a charge. The deposit still gives 45 powder." in _notice() and not "guns" in _notice(),
			"what the deposit still gives, as seven are left for the guns: " + _notice())
	await _press_for(sim, {"in_ground": 0, "guns_need": 10})
	_check("The guns need 10 powder for the next wave, and this leaves 7. The deposit is empty." in _notice(),
			"now the guns go short: " + _notice())
	sim.state.crews[0].task = "idle"
	_show(sim)
	orders.toggle_crew(1)
	_check(_text("GetCharge") == "Get charge\nGuns need it" and not _button().disabled,
			"the button says it before, and still works: " + _text("GetCharge"))
	_add_workshop(sim, 5)
	sim.state.chains.pad[0].count = 3
	_show(sim)
	_check("5 powder" in _text("GetCharge"), "a charge from the workshop takes nothing from the guns: " + _text("GetCharge"))
	_check("Still in the ground: enough for 0 powder" in StoreWords.lines(sim.snapshot()), "the list of stores has it too")
	sim.state.charges.in_ground = null
	_check(not "ground:" in "\n".join(StoreWords.lines(sim.snapshot())), "but not without a drill")


## Powder at the outpost never reaches a Mortar, but a workshop may fill both.
func test_what_mortars_lack() -> void:
	var sim := _charge_run(12)
	var need := [{"building": null, "mortars": 1, "count": 12}]
	await _press_for(sim, {"in_ground": 45, "mortars_need": need})
	_check("The Mortar still lacks 12 powder. This slows its supply. The deposit still gives 45 powder." in _notice(),
			"the message says it: " + _notice())
	sim.state.crews[0].task = "idle"
	_show(sim)
	orders.toggle_crew(1)
	_check(_text("GetCharge") == "Get charge\nGuns need it" and not _button().disabled, "so does the button: " + _text("GetCharge"))
	need[0].merge({"mortars": 2, "count": 30}, true)
	await _press_for(sim, {"guns_need": 10})
	_check("The guns need 10 powder" in _notice() and "2 Mortars still lack 30 powder. This slows their supply." in _notice(),
			"beside what the guns need: " + _notice())
	need[0].building = 2
	await _press_for(sim, {"guns_need": 0})
	_check(not "lack" in _notice(), "another place does not matter: " + _notice())
	_add_workshop(sim, 7)
	sim.state.chains.pad[0].count = 3
	await _press_for(sim, {})
	_check("2 Mortars still lack 30 powder" in _notice(), "but it does for a charge from there: " + _notice())


## Each crew takes a charge, so what one leaves for the guns can be too little after several.
func test_several_crews_and_the_guns() -> void:
	var sim := _charge_run(20)
	sim.state.charges.guns_need = 10
	_show(sim)
	orders.toggle_crew(1)
	_check("5 powder" in _text("GetCharge"), "one crew leaves enough: " + _text("GetCharge"))
	orders.choose_all_crews()
	_check(orders.chosen_crews().size() == 3 and "Guns need it" in _text("GetCharge"), "three do not: " + _text("GetCharge"))
	sim.state.charges.crews = [3]
	_show(sim)
	_check("5 powder" in _text("GetCharge"), "one that has a charge takes no other: " + _text("GetCharge"))
	sim.state.charges.crews = []
	orders.clear()
	for crew in [2, 3]:
		_send_for_one(sim, crew)
	orders.toggle_crew(1)
	_check("Guns need it" in _text("GetCharge"), "crews on their way count too: " + _text("GetCharge"))
	_send_home(sim, 1)
	_press()
	await tree.process_frame
	_check("The guns need 10 powder for the next wave, and this leaves 5." in _notice(), "and the message counts all: " + _notice())


## The order itself may have something to say, such as the work that the crew left.
func test_hides_no_other_message() -> void:
	var sim := _charge_run(12)
	sim.state.charges.in_ground = 45
	_show(sim)
	orders.toggle_crew(1)
	_send_home(sim, 1)
	_press()
	hud.notice.show_notice("Left its work.")
	await tree.process_frame
	_check("Left its work." in _notice() and "still gives 45 powder" in _notice(), "both can be read: " + _notice())


func test_why_not() -> void:
	var sim := _charge_run(3)
	orders.toggle_crew(1)
	_check("3/5 powder" in _text("GetCharge") and _button().disabled, "too little powder, and nothing makes it: " + _text("GetCharge"))
	sim.command = {}
	await _press_key(KEY_BRACKETRIGHT)
	_check(sim.command.is_empty() and "Build or repair a workshop" in _notice(), "the key says why: " + _notice())
	hud.notice.hide()
	hud.notice.show_notice("-")
	for frame in 4:
		await tree.process_frame
	await _tap_crew_order("GetCharge")
	_check(sim.command.is_empty() and "Build or repair a workshop" in _notice(), "so does a tap on the grey button: " + _notice())
	sim.state.charges.crews = [1]
	_show(sim)
	_check("Has one" in _text("GetCharge") and _button().disabled, "a crew carries only one: " + _text("GetCharge"))
	await _press_key(KEY_BRACKETRIGHT)
	_check("has a charge already" in _notice(), "the key says so: " + _notice())


func test_the_best_place() -> void:
	var sim := _charge_run(3)
	_add_workshop(sim, 7)
	orders.toggle_crew(1)
	_press()
	_check(_was_sent(sim, {"building": 2}), "the workshop has enough: %s" % sim.command)
	orders.toggle_crew(1)
	sim.state.chains.works[0].state = "out_of_use"
	_show(sim)
	_check("3/5" in _text("GetCharge") and not _button().disabled, "one that is not finished hands out nothing yet: " + _text("GetCharge"))
	sim.state.buildings.placed[0].health = 0
	_show(sim)
	_check(_button().disabled, "and a broken one never will")
	sim.state.buildings.placed[0].health = 60
	sim.state.chains.works[0].merge({"state": "working", "stocks": [{"goods": "powder", "count": 1, "holds": 10}]}, true)
	_show(sim)
	_check("3/5" in _text("GetCharge") and not _button().disabled, "a crew can wait for more")
	_press()
	_check(_was_sent(sim, {"building": 2}), "at the workshop, as no belt brings any home: %s" % sim.command)
	orders.toggle_crew(1)
	sim.state.chains.belts = [_belt_home()]
	_show(sim)
	_press()
	_check(_was_sent(sim, {"building": null}), "or else at the outpost: %s" % sim.command)
	orders.toggle_crew(1)
	sim.state.chains.pad[0].count = 5
	_show(sim)
	_check("5 powder" in _text("GetCharge"), "now there is enough for one")
	_send_for_one(sim, 2)
	_check("5/5" in _text("GetCharge"), "but another crew goes for it: " + _text("GetCharge"))


func test_words_while_it_waits() -> void:
	var sim := _charge_run(3)
	_add_workshop(sim, 0)
	sim.state.chains.belts = [_belt_home()]
	_show(sim)
	orders.toggle_crew(1)
	# As the real simulation does at once on the order.
	sim.state.crews[0].task = "fetch_charge"
	_press()
	await tree.process_frame
	_check("waits there" in _notice() and "3 of 5" in _notice(), "a message says what it waits for: " + _notice())


func test_who_has_one() -> void:
	var sim := _charge_run(12)
	var narrow := view._crews[2].number.font_size_on_map().x
	sim.state.charges.crews = [2]
	_show(sim)
	var badge: CrewBadge = view._crews[2].number
	_check(badge.has_charge and not view._crews[1].number.has_charge, "the badge has a mark")
	_check(badge.font_size_on_map().x > narrow and badge.text.ends_with("2"), "with room for it: " + badge.text)
	_check((_control("Crew2").get_node("Charge") as Control).visible and not (_control("Crew1").get_node("Charge") as Control).visible,
			"and so has its button")
	hud.targets.open()
	await tree.process_frame
	_check(_list_has("10 rare metal or more, and gathers it 4× as fast"), "the list says what it does")
	_check(_list_has("enough for 2 charges"), "and how many there could be")
	hud.targets.close()
	sim.state.charges.crews = []
	_show(sim)
	_check(not badge.has_charge and badge.font_size_on_map().x == narrow, "the mark goes with the charge")


func test_stores() -> void:
	var sim := _charge_run(12)
	_check(_text("Goods").trim_suffix(" ›") == "Powder 12/20, 2 charges", "the stores have both numbers: " + _text("Goods"))
	sim.state.chains.pad[0].count = 5
	_show(sim)
	_check(_text("Goods").trim_suffix(" ›") == "Powder 5/20, 1 charge", "one: " + _text("Goods"))
	sim.state.chains.pad[0].count = 4
	_show(sim)
	_check(_text("Goods").trim_suffix(" ›") == "Powder 4/20, 0 charges", "none: " + _text("Goods"))
	sim.state.chains.pad[0].count = 12
	sim.state.charges["guns_need"] = 15
	_show(sim)
	_check(_text("Goods").trim_suffix(" ›") == "Powder 12/20, 2 charges, guns need 15", "what the guns need, also if it is more: " + _text("Goods"))


func test_events_are_told() -> void:
	_charge_run(12)
	hud.notice.hide()
	_event({"type": "charge_taken", "crew": 1, "building": null, "x": 8192, "y": 8192})
	_event({"type": "charge_used", "crew": 1, "pile": 4, "x": 6000, "y": 6000})
	var said := view._rising.filter(func(words: Variant) -> bool: return is_instance_valid(words)).map(
			func(words: MapLabel) -> String: return words.text)
	_check("Charge" in said and "Blown open: 4× as fast" in said, "the map shows both: %s" % [said])
	_check(not hud.notice.visible, "a crew that was sent says so as it finishes")
	_event({"type": "crew_finished", "crew": 1, "x": 8192, "y": 8192, "reason": "charge_taken"})
	_check("Flint has a charge" in _notice(), "and a message: " + _notice())


func test_a_crew_takes_one_by_itself() -> void:
	var sim := _charge_run(12)
	sim.state.crews[1].task = "shelter"
	_show(sim)
	hud.notice.hide()
	var taken := {"type": "charge_taken", "crew": 2, "building": null, "x": 8192, "y": 8192}
	_event(taken)
	_check(hud.notice.visible and _notice() == "Ember took 5 powder as a charge, to gather the next rich slag 4× as fast.",
			"it says what was taken and why: " + _notice())
	hud.notice.hide()
	_event(taken)
	_check(not hud.notice.visible, "once in a run")


func test_the_workshop_says_it() -> void:
	var sim := _charge_run(0)
	_add_workshop(sim, 0)
	sim.state.buildings.kinds = [{"kind": "powder_workshop", "width": 2, "depth": 2, "price": {"metal": 40, "rare_metal": 0},
			"build_seconds": 5, "health": 60, "makes": "powder"}]
	_show(sim)
	var feature: BuildingsFeature
	for one in screen.find_children("*", "", true, false):
		if one is BuildingsFeature:
			feature = one
	var why := "Crews use powder to gather rich slag 4× as fast."
	orders.choose_thing(feature, 2, "")
	_check(why in feature._panel._words.text, "its panel: " + feature._panel._words.text)
	TextSize.apply(tree, 2.0)
	_show(sim)
	_check(why not in feature._panel._words.text, "without room for it in large text")
	TextSize.apply(tree, 1.0)
	_check(feature._what_for({"kind": "ground_gun"}).is_empty(), "nothing about it for another building")
	orders.clear()


func test_what_powder_is_for() -> void:
	var sim := _charge_run(0)
	_check(ChargeWords.what_for(sim.snapshot()) == "Crews use powder to gather rich slag 4× as fast.",
			"without guns: " + ChargeWords.what_for(sim.snapshot()))
	var gun := {"kind": "ground_gun", "reach": 2048, "damage_per_second": 10,
			"powder": {"goods": "powder", "goods_each": 5, "damage_per_second": 20}}
	sim.state.buildings.kinds = [gun]
	_check(ChargeWords.what_for(sim.snapshot()).begins_with("Powder makes guns hit machines 2× as hard. Crews "),
			"with them: " + ChargeWords.what_for(sim.snapshot()))
	sim.state.erase("charges")
	_check(ChargeWords.what_for(sim.snapshot()) == "Powder makes guns hit machines 2× as hard.", "for guns alone")
	sim.state.buildings.kinds = []
	_check(ChargeWords.what_for(sim.snapshot()).is_empty(), "nothing uses it")


func test_everything_has_words() -> void:
	for key: String in ["screen.refused.has_charge", "screen.crew.task.fetch_charge", "screen.crew.short.fetch_charge",
			"screen.crew.finished.charge_taken", "accessibility.crew.fetch_charge", "screen.left_work.to.fetch_charge"]:
		_check(tr(key) != key, key + " has words")


## Beside everything else that a crew can be told.
func test_fits_on_phones() -> void:
	var sim := _charge_run(3)
	_add_workshop(sim, 0)
	sim.state.pad.health = 50
	sim.state.charges.merge({"crews": [2], "guns_need": 15, "in_ground": 60}, true)
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			tree.root.size = size
			_show(sim)
			orders.clear()
			orders.toggle_crew(1)
			for frame in 14:
				await tree.process_frame
			var when := "at %s, %s" % [size, factor]
			var scroll := _control("OrderScroll") as ScrollContainer
			if factor == 1.0:
				_check(_too_high() <= 0.0, "nothing scrolls " + when)
				_check((_control("TopScroll") as ScrollContainer).get_global_rect().grow(1).encloses(
						_control("Goods").get_global_rect()), "the powder is in view " + when)
			_check(_control("StatusPanel").get_global_rect().end.x <= size.x, "the stores are not cut off " + when)
			await _show_crew_orders()
			for frame in 4:
				await tree.process_frame
			_scroll_to(_button())
			await tree.process_frame
			var rect := _button().get_global_rect()
			_check(rect.size.x >= 48 and rect.size.y >= 48 and tree.root.get_visible_rect().encloses(rect)
					and _row_of(_button()).get_global_rect().grow(1).encloses(rect), "the button can be reached %s: %s" % [when, rect])
			_check(rect.position.x >= hud.safe_part().position.x - 1.0 and rect.end.x <= hud.safe_part().end.x + 1.0,
					"and no edge of the screen cuts it %s: %s" % [when, rect])
			var mark := _control("Crew2").get_node("Charge") as Control
			_check(_control("Crew2").get_global_rect().encloses(mark.get_global_rect()), "the mark is on its button " + when)
	TextSize.apply(tree, 1.0)
	# Here Gather stands in the same row, which is then too narrow for buttons as wide as each other.
	tree.root.size = Vector2i(320, 640)
	for frame in 14:
		await tree.process_frame
	var last := _button().get_global_rect()
	_check(_row_of(_control("Gather")) == _row_of(_button()), "Gather is among the orders for the crew")
	_check(last.end.x <= hud.safe_part().end.x + 1.0, "and the last of them is not cut off: %s in %s" % [last, hud.safe_part()])


func _charge_run(powder: int) -> FakeSim:
	var sim := _new_paused_run()
	sim.state["buildings"] = {"kinds": [], "placed": []}
	sim.state["chains"] = {"deposits": [], "works": [], "belts": [], "pad": [{"goods": "powder", "count": powder, "holds": 20}]}
	sim.state["charges"] = {"goods": "powder", "goods_each": 5, "gather_times": 4, "least_rare_metal": 10, "crews": []}
	_show(sim)
	return sim


func _add_workshop(sim: FakeSim, powder: int) -> void:
	sim.state.buildings.placed = [{"id": 2, "kind": "powder_workshop", "x": SHOP.x, "y": SHOP.y, "width": 2, "depth": 2,
			"tile_x": 0, "tile_y": 0, "health": 60, "max_health": 60, "ready_at_step": 0, "refund": 20}]
	sim.state.chains.works = [{"building": 2, "makes": "powder", "state": "working", "lacks": null,
			"stocks": [{"goods": "sulphur", "count": 9, "holds": 10}, {"goods": "powder", "count": powder, "holds": 10}]}]
	_show(sim)


func _belt_home() -> Dictionary:
	return {"id": 1, "from": 2, "to": null, "goods": "powder", "route": [{"x": SHOP.x, "y": SHOP.y}, {"x": 8192, "y": 8192}],
			"tiles": 10, "goods_an_hour": 720, "goods_a_fall": 36, "cuts": [], "waits": false, "ready_at_step": 0, "refund": 3}


func _send_for_one(sim: FakeSim, crew: int) -> void:
	sim.state.crews[crew - 1].merge({"task": "fetch_charge", "target_x": 8192, "target_y": 8192}, true)
	_show(sim)


func _button() -> Button:
	return _control("GetCharge")


## Sends crew 1 with these things in the part about charges, and keeps what is said.
func _press_for(sim: FakeSim, charges: Dictionary) -> void:
	sim.state.charges.merge(charges, true)
	sim.state.crews[0].task = "idle"
	_show(sim)
	orders.clear()
	orders.toggle_crew(1)
	# As the real simulation does at once on the order.
	_send_home(sim, 1)
	_press()
	await tree.process_frame


## Sends a crew for a charge at the outpost without showing it yet.
func _send_home(sim: FakeSim, crew: int) -> void:
	sim.state.crews[crew - 1].merge({"task": "fetch_charge", "target_x": 8192, "target_y": 8192}, true)


func _press() -> void:
	_button().pressed.emit()


func _show(sim: FakeSim) -> void:
	sim.steps += 1
	_sim.advanced.emit(sim.steps)


func _event(event: Dictionary) -> void:
	_sim.event_received.emit(event.merged({"step": 1}))


func _was_sent(sim: FakeSim, order: Dictionary) -> bool:
	return sim.command.merged(order, true) == sim.command


func _notice() -> String:
	return hud.notice.find_children("*", "Label", true, false).reduce(
			func(all: String, label: Label) -> String: return all + label.text, "")


func _list_has(words: String) -> bool:
	return hud.targets.find_children("*", "Button", true, false).any(
			func(row: Button) -> bool: return words in row.text)
