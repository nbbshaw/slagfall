extends "screen_test.gd"
## Guard rigs fight for the player, who chooses one or all of them and sends them to a place.

## Phones in both directions, the smallest first, and then computers.
const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360), Vector2i(600, 360), Vector2i(412, 915), Vector2i(915, 412), Vector2i(1280, 720), Vector2i(1920, 1080), Vector2i(2560, 1494)]


func test_nothing_shows_without_them() -> void:
	_new_paused_run()
	await _frames()
	_check(not _control("Rigs").is_visible_in_tree(), "a run without rigs has no button for them")
	_check(not _control("GuardRig").visible, "and sells none")


func test_each_has_a_badge_and_a_button() -> void:
	var sim := await _rig_run(2)
	_check(_text("Rigs") == "2\nRigs", "how many there are: " + _text("Rigs"))
	_check(not _control("Rig1").is_visible_in_tree(), "the rest shows only when it is asked for")
	var pause := _control("Pause").get_global_rect()
	var high := hud.orders.size.y
	await _tap(_centre("Rigs"))
	await _frames()
	_check(_control("Rig1").is_visible_in_tree() and _control("AllRigs").is_visible_in_tree(), "the button shows them")
	_check(not _control("Shelter").is_visible_in_tree(), "in the places of the orders")
	_check(_control("Pause").get_global_rect() == pause and hud.orders.size.y == high, "and nothing else moves")
	_check(_text("Rig1") == "1\nGuards", "a button says what its rig does: " + _text("Rig1"))
	var second := _control("Rig2").get_global_rect()
	sim.state.fighters.all.remove_at(0)
	_show(sim)
	await _frames()
	_check(_control("Rig2").get_global_rect() == second, "losing one moves none of the others")
	_check(_rigs()._rigs.size() == 1, "the lost one is not drawn")
	await _tap(_centre("Rigs"))
	await _frames()
	_check(_control("Shelter").is_visible_in_tree() and not _control("AllRigs").is_visible_in_tree(), "again, it brings the orders back")


func test_all_of_them_go_where_the_player_taps() -> void:
	var sim := await _rig_run(3)
	await _tap(_centre("Rigs"))
	await _frames()
	await _tap(_centre("AllRigs"))
	_check(_rigs()._chosen == [1, 2, 3], "all of them wait for a place")
	_check("Rigs 1, 2 and 3: tap where" in _text("Notice"), "a message says so: " + _text("Notice"))
	await _tap(_centre("Rig2"))
	_check(_rigs()._chosen == [1, 3] and not _pressed("Rig2"), "a press takes one of them out")
	_check("Rigs 1 and 3" in _text("Notice"), "and the message follows: " + _text("Notice"))
	sim.command = {}
	await _tap(_on_screen(7600, 6800))
	_check(sim.command.get("type") == "send_fighters" and sim.command.get("fighters") == [1, 3], "one order for both: %s" % sim.command)
	_check(Vector2(sim.command.x, sim.command.y).distance_to(Vector2(7600, 6800)) < 40.0, "to that place")
	_check(_rigs()._chosen.is_empty() and not hud.notice.visible, "which lets go of them")
	_check(_control("Rig1").is_visible_in_tree(), "and leaves the row open for the next order")
	sim.command = {}
	await _tap(_on_screen(7600, 6800))
	_check(sim.command.is_empty(), "so that the next tap sends nobody")


func test_a_refused_order_keeps_them() -> void:
	var sim := await _rig_run(2)
	_rigs()._choose_all()
	hud.notice.hide()
	sim.command = {}
	sim.refusal = "no_way_there"
	await _tap(_on_screen(7600, 6800))
	_check(sim.command.get("type") == "send_fighters", "the order was given")
	_check(_rigs()._chosen == [1, 2], "they still wait, so that the player can correct it")
	_check(hud.notice.visible, "and it says why")


func test_a_badge_means_its_rig() -> void:
	var sim := await _rig_run(2)
	await _tap(_badge(1))
	_check(_rigs()._chosen == [1] and hud.orders.rigs.is_open, "a tap on a badge chooses that rig")
	_check(_rigs()._rigs[1].badge.is_chosen() and not _rigs()._rigs[2].badge.is_chosen(), "and lights it up")
	await _tap(_badge(2))
	_check(_rigs()._chosen == [1, 2], "another one joins it")
	await _tap(_badge(1))
	await _tap(_badge(2))
	_check(_rigs()._chosen.is_empty() and orders.choice == Orders.Choice.NOTHING, "and a second tap lets each go")
	orders.toggle_crew(1)
	await _frames()
	await _tap(_badge(2))
	_check(_rigs()._chosen == [2] and orders.chosen_crew() == 0, "it also takes over from a crew")
	sim.command = {}
	var crew: Dictionary = sim.state.crews[1]
	await _tap(_crew_badge(crew.id))
	_check(orders.chosen_crew() == crew.id and sim.command.is_empty(), "a crew's badge means the crew")
	_check(_rigs()._chosen.is_empty() and not hud.orders.rigs.is_open, "and puts the rigs away")


func test_they_go_out_to_meet_an_enemy() -> void:
	var sim := await _rig_run(1)
	var route := [{"x": 128, "y": 8192}, {"x": 8192, "y": 8192}]
	sim.state["waves"] = {"coming": null, "phase_waits_until_step": null, "reach": 384, "enemies": [
			{"id": 1, "kind": "marcher", "x": 3000, "y": 8192, "at_pad": false, "health": 100, "max_health": 100}],
			"here": {"fall": 1, "last_stand": false, "timing": "in_calm", "kind": "marcher", "count": 1, "to_come": 0, "left": 1, "route": route}}
	_show(sim)
	_rigs()._choose_all()
	var waves: RegionFeature = screen.get_node("Features").get_children().filter(func(one: Node) -> bool: return one is WavesFeature)[0]
	orders.pick(waves.things(sim.snapshot())[0].merged({"feature": waves}))
	_check(sim.command.get("type") == "send_fighters" and sim.command.y == 8192 and sim.command.x > 3000, "ahead of it on its way: %s" % sim.command)


func test_a_message_asks_for_rigs_only_if_none_is_there() -> void:
	var sim := await _rig_run(1)
	sim.state["waves"] = {"coming": null, "here": null, "phase_waits_until_step": null, "reach": 384, "enemies": []}
	var rig: Dictionary = sim.state.fighters.all[0]
	# One that shoots at something far away is no help there.
	sim.state.waves.enemies = [{"id": 2, "kind": "marcher", "x": 2300, "y": 8192, "at_pad": false, "health": 100, "max_health": 100}]
	rig.merge({"x": 2000, "enemy": 2}, true)
	_show(sim)
	_event({"type": "enemy_reached_pad", "enemy": 1, "x": 7600, "y": 8192})
	_check("Send your guard rig to" in _text("Notice"), "it asks for them: " + _text("Notice"))
	_event({"type": "wave_started", "timing": "through_the_fall", "count": 1, "fall": 1})
	rig.merge({"x": 8192, "y": 8192}, true)
	_show(sim)
	_event({"type": "enemy_reached_pad", "enemy": 1, "x": 7600, "y": 8192})
	_check("Send" not in _text("Notice"), "one at the outpost fights by itself: " + _text("Notice"))


func test_a_tap_on_the_outpost_calls_them_back() -> void:
	var sim := await _rig_run(2)
	sim.state.fighters.all[0].merge({"x": 8192, "y": 8192, "sheltered": true, "home": "slag"}, true)
	sim.state.phase = "fall"
	_show(sim)
	_rigs()._choose_all()
	sim.command = {}
	await _tap(_on_screen(8192, 8192))
	_check(sim.command.get("type") == "send_fighters" and sim.command.get("fighters") == [1, 2], "both are sent there: %s" % sim.command)
	_check(_rigs().things(sim.snapshot()).size() == 2, "the list of the map still has the one in the shelter")


func test_a_driving_one_keeps_its_badge_together() -> void:
	var sim := await _rig_run(1)
	var rig: Dictionary = sim.state.fighters.all[0]
	rig.merge({"x": 8192, "y": 8192, "sheltered": true}, true)
	_show(sim)
	await _frames()
	rig.merge({"sheltered": false, "target_x": 9000, "route": [{"x": 9000, "y": 8192}]}, true)
	rig.x += 20
	sim.steps += 1
	_show(sim)
	await _frames()
	var badge := _rigs()._rigs[1].badge
	_check(badge._badge.offset == badge.offset * CrewBadge.SHARPNESS, "the plate is where the number is")


func test_a_mark_shows_who_stands_in_a_landing_zone() -> void:
	var sim := await _rig_run(2)
	var rig: Dictionary = sim.state.fighters.all[0]
	sim.state.phase = "fall"
	sim.state.zones = [{"zone": 4, "x": rig.x + 500, "y": rig.y, "radius": 300, "likely_size": 1, "blast_radius": 400, "lands_at_step": sim.steps + 200}]
	_show(sim)
	_sim.set_paused(false)
	_sim.set_speed(4)
	hud.notice.hide()
	_event({"type": "fighter_in_zone", "fighter": 1, "zone": 4, "x": rig.x, "y": rig.y, "lands_at_step": sim.steps + 200})
	var shapes := _rigs()._rigs
	_check(shapes[1].badge.in_zone and shapes[1]._warning.visible, "the rig and its badge have a mark")
	_check(not shapes[2].badge.in_zone, "the other has none")
	_check(_sim.speed == 4 and not _sim.paused and not hud.notice.visible, "nothing slows down, pauses or speaks up")
	_check("Slag may hurt it" in _rigs().things(sim.snapshot())[0].text, "the list of the map says it in words")
	rig.x -= 300
	_show(sim)
	_check(not shapes[1].badge.in_zone and not shapes[1]._warning.visible, "it is gone once the rig is out of reach")
	rig.x += 300
	_show(sim)
	_event({"type": "fighter_in_zone", "fighter": 1, "zone": 4, "x": rig.x, "y": rig.y, "lands_at_step": sim.steps + 200})
	sim.state.zones = []
	_show(sim)
	_check(not shapes[1].badge.in_zone, "or once the slag is down")


func test_an_upgraded_one_has_its_own_numbers() -> void:
	var sim := await _rig_run(2)
	sim.state.fighters.all[0].merge({"health": 150, "max_health": 200, "reach": 768})
	sim.state.fighters.all[0].health = 150
	_rigs()._choose_all()
	_show(sim)
	await _frames()
	var shapes := _rigs()._rigs
	_check(shapes[1].reach == 768 and shapes[1]._reach.visible and shapes[2].reach == 512, "its ring is wider")
	_check(shapes[1].badge._parts == 6 and shapes[2].badge._parts == 8, "its bar counts from its own full health")
	_check("150 of 200" in _rigs().things(sim.snapshot())[0].text, "so does the list of the map")


func test_it_says_that_they_wait_in_the_shelter() -> void:
	var sim := await _rig_run(2)
	sim.state["waves"] = {"coming": null, "here": null, "phase_waits_until_step": null, "reach": 384, "enemies": []}
	sim.state.phase = "warning"
	for rig: Dictionary in sim.state.fighters.all:
		rig.home = "slag"
		_event({"type": "fighter_goes_home", "fighter": rig.id, "reason": "slag", "x": 8192, "y": 8192})
	hud.notice.show_notice("About slag")
	_show(sim)
	_check(_text("Notice") == "About slag", "the message about slag comes first")
	sim.steps += 200
	_show(sim)
	_check(_text("Notice") == "Your rigs shelter until the slag is down.", "then one for all rigs: " + _text("Notice"))
	sim.state.waves.here = {"fall": 1, "last_stand": false, "timing": "through_the_fall", "count": 3, "left": 3, "to_come": 3, "route": [{"x": 128, "y": 8192}, {"x": 8192, "y": 8192}]}
	sim.state.fighters.all[1].home = null
	for again in 2:
		_event({"type": "fighter_goes_home", "fighter": 1, "reason": "slag", "x": 8192, "y": 8192})
		sim.steps += 200
		_show(sim)
		_check(("Send it out to stop the machines" in _text("Notice")) == (again == 0), "with machines on their way, what the player can do: " + _text("Notice"))
		sim.state.fighters.all[0].home = null
		hud.notice.show_notice("Sent out")


func test_keys_do_the_same() -> void:
	var sim := await _rig_run(2)
	await _press_key(KEY_0)
	_check(_rigs()._chosen == [1, 2] and hud.orders.rigs.is_open, "one key chooses all of them")
	orders.pick({"kind": "pad", "id": 0, "x": 8192, "y": 8192})
	_check(sim.command.get("type") == "send_fighters" and sim.command.x == 8192, "the list of the map sends them")
	await _press_key(KEY_0)
	_check(not hud.orders.rigs.is_open, "and the key puts them away")
	_rigs()._choose_all()
	await _press_key(KEY_ESCAPE)
	_check(_rigs()._chosen.is_empty() and hud.orders.rigs.is_open, "Escape lets go of them first")
	await _press_key(KEY_ESCAPE)
	_check(not hud.orders.rigs.is_open, "and then closes the row")


func test_buying_one() -> void:
	var sim := await _rig_run(1)
	sim.state.metal = 20
	_show(sim)
	var offer := _control("GuardRig") as Button
	_check("90 metal" in offer.text and offer.disabled, "it shows the price, and is grey without the metal")
	sim.state.metal = 200
	_show(sim)
	await _tap_in_build("GuardRig")
	_check(sim.command.get("type") == "buy_fighter", "a press buys one")
	_event({"type": "fighter_bought", "metal": 90, "x": 8192, "y": 8192, "ready_at_step": sim.steps + 200})
	await _frames(1)
	_check("10 seconds" in _text("Notice") and "next one" not in _text("Notice"), "it says when it is there: " + _text("Notice"))
	_event({"type": "fighter_bought", "metal": 90, "x": 8192, "y": 8192, "ready_at_step": sim.steps + 200})
	sim.state.fighters.metal_cost = 120
	_show(sim)
	await _frames(1)
	_check("costs 120 metal, 30 more than this one" in _text("Notice"), "and why the next one costs more: " + _text("Notice"))
	_check("120" in offer.text, "which its button says too: " + offer.text)
	sim.command = {}
	_rigs().row.open(true)
	await _press_key(KEY_F3)
	_check(sim.command.get("type") == "buy_fighter", "its key buys one too, also while the rigs hide Build")
	sim.state.fighters.ready_at_steps = [sim.steps + 200]
	sim.state.fighters.most = 2
	_show(sim)
	_check(offer.disabled and "no room" in offer.get_meta(&"why"), "the one on order takes the last place")


func test_it_turns_shoots_and_is_hurt() -> void:
	var sim := await _rig_run(1)
	sim.state["waves"] = {"coming": null, "here": null, "phase_waits_until_step": null, "reach": 384, "enemies": [
			{"id": 1, "kind": "marcher", "x": 7000, "y": 6000, "at_pad": false, "health": 100, "max_health": 100}]}
	var rig: Dictionary = sim.state.fighters.all[0]
	rig.enemy = 1
	rig.health = 60
	_show(sim)
	var shape: RigShape = _rigs()._rigs[1]
	for frame in 40:
		shape.draw(1.0, 0.1)
	_check(is_equal_approx(wrapf(shape._top_heading, -PI, PI), atan2(float(7000 - rig.x), float(6000 - rig.y))), "its top points at the enemy")
	_check("shooting" in _rigs().things(sim.snapshot())[0].text and "60 of 150" in _rigs().things(sim.snapshot())[0].text, "the list says it too")
	_check(shape.badge._parts < RigBadge.PARTS, "its badge has a bar for the health that is left")
	_event({"type": "fighter_fired", "fighter": 1, "x": rig.x, "y": rig.y, "enemy": 1, "enemy_x": 7000, "enemy_y": 6000, "damage": 15})
	var waves: RegionFeature = screen.get_node("Features").get_children().filter(func(one: Node) -> bool: return one is WavesFeature)[0]
	_check(waves._shapes._hits.has("rig 1"), "a shot is a line to the enemy")
	_event({"type": "fighter_goes_home", "fighter": 1, "reason": "damage", "x": 8192, "y": 8192})
	_check("home for repairs" in _text("Notice"), "it says why it leaves: " + _text("Notice"))
	rig.merge({"x": 8192, "y": 8192, "sheltered": true, "home": "damage", "enemy": null}, true)
	_show(sim)
	_check(not shape._base.visible and shape.badge.visible, "in the shelter only its badge shows")
	_check("repaired" in _rigs().things(sim.snapshot())[0].text, "and it is repaired there")


func test_a_lost_one_leaves_its_wreck() -> void:
	var sim := await _rig_run(2)
	_event({"type": "phase_started", "phase": "warning", "fall": 1})
	sim.state.phase = "fall"
	_show(sim)
	_event({"type": "fighter_lost", "fighter": 1, "x": 9000, "y": 7000})
	_check("Rig 1 is destroyed" in _text("Notice"), "a message says it: " + _text("Notice"))
	_event({"type": "wreck_left", "pile": 9, "x": 9000, "y": 7000, "metal": 30})
	sim.state.piles.append({"id": 9, "x": 9000, "y": 7000, "size": 1, "metal": 30, "rare_metal": 0, "heat": 0, "heat_percent": 0,
			"cools_at_step": null, "rare_metal_after_cooling": 0})
	sim.state.fighters.all.remove_at(0)
	_show(sim)
	_check(_rigs()._wrecks.size() == 1, "its wreck lies there")
	_check(_rigs().report(false) == "Rig 1 was destroyed." and _rigs().losses() == 1, "the report counts it: " + _rigs().report(false))
	_event({"type": "wreck_left", "pile": 10, "x": 6000, "y": 7000, "metal": 10})
	_check(_rigs()._wrecks.size() == 1, "one of an enemy is not ours")
	sim.state.piles.pop_back()
	_show(sim)
	_check(_rigs()._wrecks.is_empty(), "and it goes with its metal")
	_event({"type": "phase_started", "phase": "salvage", "fall": 1})
	sim.state.phase = "calm"
	_show(sim)
	_event({"type": "fighter_lost", "fighter": 2, "x": 9000, "y": 7000})
	_event({"type": "phase_started", "phase": "warning", "fall": 2})
	_check(_rigs().report(false) == "Rig 2 was destroyed." and _rigs().losses() == 1, "the next report has only the one lost in calm, and counts it")
	_show(sim)
	_event({"type": "wreck_left", "pile": 11, "x": 6000, "y": 7000, "metal": 10})
	_check(_rigs()._wrecks.is_empty(), "a wreck that comes later is not that rig's")
	sim.state.outcome = "pad_lost"
	_show(sim)
	_rigs()._toggle(2)
	_check("over" in _text("Notice"), "after the run nobody takes orders: " + _text("Notice"))


func test_fits_every_phone() -> void:
	var sim := await _rig_run(6)
	sim.state.fighters.all[2].health = 40
	sim.state.fighters.all[3].merge({"home": "damage", "sheltered": true, "health": 60}, true)
	_show(sim)
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	for factor: float in [1.0, 1.3, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			var strip := Vector2i(0, 40) if size.y > size.x else Vector2i(40, 0)
			area.clear_part = func() -> Rect2i: return Rect2i(strip, size - strip)
			tree.root.size = size
			area._fit_screen()
			hud.orders.rigs.open(false)
			orders.clear()
			await _frames()
			var said := " at %d by %d, %d%%" % [size.x, size.y, roundi(factor * 100)]
			var still := ["Pause", "Crew1", "Rigs"].map(func(part: String) -> Rect2: return _control(part).get_global_rect())
			_check(_control("Rigs").is_visible_in_tree(), "the button for rigs is there" + said)
			var high := hud.orders.size.y
			hud.orders.rigs.open(true)
			_rigs()._choose_all()
			await _frames()
			var clear_part := Rect2(strip, size - strip)
			var seen: Array[Rect2] = []
			for part: String in ["Pause", "Crew1", "Crew2", "Crew3", "Rigs", "Rig1", "Rig2", "Rig3", "Rig4", "Rig5", "Rig6", "AllRigs"]:
				var button := _control(part) as Button
				var place := button.get_global_rect()
				_check(button.is_visible_in_tree() and clear_part.encloses(place), part + " is in sight" + said)
				_check(minf(place.size.x, place.size.y) >= OrderBar.FINGER, part + " is large enough for a finger" + said)
				_check(not seen.any(func(other: Rect2) -> bool: return other.intersects(place)), part + " covers no other" + said)
				seen.append(place)
				# In large text the picture on a rig may be smaller, but never the number.
				var words: String = (button as CrewButton).words if button is CrewButton else ""
				var wide := (button as CrewButton).width_for(words) if "\n" in words or part == "Rigs" \
						else (button as CrewButton)._line_width((button as CrewButton)._first, words) + 12.0 if button is CrewButton \
						else button.get_minimum_size().x
				_check(wide <= place.size.x + 0.5, part + " has room for its words" + said + ": %s in %s" % [wide, place.size.x])
			if size.x > size.y:
				for button: Button in hud.orders._actions.get_children():
					_check(not button.is_visible_in_tree(), "%s makes way for them" % button.name + said)
			if not _control("Shelter").is_visible_in_tree():
				_check(["Pause", "Crew1", "Rigs"].map(func(part: String) -> Rect2: return _control(part).get_global_rect()) == still
						and hud.orders.size.y == high, "nothing moves as the rigs open" + said)
			else:
				_check(size.y > size.x and _control("CloseRigs").is_visible_in_tree() and _control("Rigs").get_global_rect() == still[2], "upright they stand above the crews" + said)
	TextSize.apply(tree, 1.0)
	area.clear_part = was_clear
	area.on_phone = false
	tree.root.size = Vector2i(1280, 720)
	area._fit_screen()


func test_upgrading_one() -> void:
	var sim := await _rig_run(2)
	var part := {"on": "fighter", "rare_metal": 0, "metal": 40, "reach": 512}
	sim.state.metal = 100
	sim.state["upgrades"] = {"fitted": [], "parts": [part.merged({"upgrade": "extra_plates", "needs": null, "max_health": 190}),
			part.merged({"upgrade": "double_armor", "needs": "extra_plates", "rare_metal": 10, "max_health": 300}),
			part.merged({"upgrade": "long_gun", "needs": "extra_plates", "rare_metal": 10, "max_health": 150, "reach": 1024}, true)]}
	_show(sim)
	await _frames()
	await _tap(_badge(1))
	await _frames()
	_check(_control("UpgradeRig").is_visible_in_tree() and not _control("AllRigs").is_visible_in_tree(), "one that is chosen can be upgraded")
	await _tap(_centre("UpgradeRig"))
	var words := _control("UpgradePanel").find_child("PlacingWords", true, false) as Label
	_check(_control("UpgradePanel").is_visible_in_tree() and "Extra plates. 27% more health." in words.text, "the first step: " + words.text)
	_check("The guard rig must be at the outpost" in words.text, "it has to be at the outpost: " + words.text)
	sim.state.fighters.all[0].merge({"x": sim.state.pad.x, "y": sim.state.pad.y}, true)
	_show(sim)
	_check("must be at the outpost" not in words.text, "there it can be fitted: " + words.text)
	sim.command = {}
	await _tap(_centre("FitUpgrade"))
	_check(sim.command.get("type") == "fit_upgrade" and sim.command.upgrade == "extra_plates" and sim.command.id == 1, "the button pays: %s" % sim.command)
	_event({"type": "upgrade_fitted", "upgrade": "extra_plates", "on": "fighter", "id": 1, "x": 0, "y": 0, "metal": 40, "rare_metal": 0, "ready_at_step": 1})
	_check("Extra plates is fitted to the guard rig" in _text("Notice"), "a message says so: " + _text("Notice"))
	sim.state.upgrades.fitted = [{"on": "fighter", "id": 1, "upgrade": "extra_plates"}]
	sim.state.fighters.all[0].merge({"health": 190, "max_health": 190, "reach": 512}, true)
	_show(sim)
	_check("190 of 190" in _rigs().things(sim.state)[0].text and "Extra plates" in _rigs().things(sim.state)[0].text, "the list has both: " + _rigs().things(sim.state)[0].text)
	_check("150 of 150" in _rigs().things(sim.state)[1].text, "the other one is as before")
	orders.clear()
	_rigs()._toggle(1)
	await _frames()
	await _press_key(KEY_U)
	await _press_key(KEY_U)
	_check("100% farther. 21% less health." in words.text, "then the choice: " + words.text)
	_rigs()._toggle(2)
	await _frames()
	_check(not _control("UpgradePanel").visible, "two at once get none")
	_rigs()._toggle(1)
	await _frames()
	_check(_control("UpgradeRig").is_visible_in_tree(), "the second one alone can be upgraded")
	sim.state["rams"] = {"all": [{"fighter": 2}]}
	_show(sim)
	await _frames()
	_check(not _control("UpgradeRig").is_visible_in_tree(), "but not if it is a ram")
	_rigs()._toggle(1)
	await _frames()
	_check(_control("AllRigs").is_visible_in_tree() and not _control("UpgradeRig").is_visible_in_tree(), "and the button for all is back")


func test_upgrading_fits_every_phone() -> void:
	var sim := await _rig_run(6)
	var part := {"on": "fighter", "needs": "extra_plates", "rare_metal": 10, "metal": 40, "reach": 512, "max_health": 300}
	sim.state.metal = 100
	sim.state["upgrades"] = {"fitted": [{"on": "fighter", "id": 1, "upgrade": "extra_plates"}],
			"parts": [part.merged({"upgrade": "extra_plates", "needs": null, "max_health": 190}, true), part.merged({"upgrade": "double_armor"}), part.merged({"upgrade": "long_gun", "max_health": 150, "reach": 1024}, true)]}
	_show(sim)
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	for factor: float in [1.0, 1.3, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			var strip := Vector2i(0, 40) if size.y > size.x else Vector2i(40, 0)
			area.clear_part = func() -> Rect2i: return Rect2i(strip, size - strip)
			tree.root.size = size
			area._fit_screen()
			orders.clear()
			_rigs()._toggle(1)
			await _frames()
			var said := " at %d by %d, %d%%" % [size.x, size.y, roundi(factor * 100)]
			# An upright phone with room for all orders shows the usual button, and the rigs' row stays as it is.
			var is_own := _control("UpgradeRig").is_visible_in_tree()
			_check(is_own != _control("Upgrade").is_visible_in_tree() and is_own != _control("AllRigs").is_visible_in_tree(), "one button for upgrades" + said)
			var own := "UpgradeRig" if is_own else "Upgrade"
			var button := _control(own) as Button
			if is_own and size.y > size.x:
				_check(button.text == "upgrades.upgrade", "half a row has room for the whole word" + said)
			_check(button.is_visible_in_tree() and minf(button.size.x, button.size.y) >= OrderBar.FINGER, "it can be pressed" + said)
			_check(button.get_minimum_size().x <= button.size.x + 0.5, "it has room for its word" + said + ": %s in %s" % [button.get_minimum_size().x, button.size.x])
			var high := hud.orders.size.y
			button.pressed.emit()
			await _frames()
			if factor == 2.0 and size == Vector2i(600, 360):
				# The smallest screen with the largest text has to scroll to the button that pays.
				hud._order_scroll.scroll_by(5.0)
				await _frames()
				_check(Rect2(strip, size - strip).encloses(_control("FitUpgrade").get_global_rect()), "scrolling shows the button that pays" + said)
				continue
			for name: String in ["Pause", "Rig1", "Rig6", own, "Part_double_armor", "Part_long_gun", "FitUpgrade"]:
				_check(_control(name).is_visible_in_tree() and Rect2(strip, size - strip).encloses(_control(name).get_global_rect()),
						name + " is in sight with the choice open" + said + ": %s" % _control(name).get_global_rect())
			_check(size.y > size.x or hud.orders.size.y == high, "nothing moves for it" + said)
	TextSize.apply(tree, 1.0)
	area.clear_part = was_clear
	area.on_phone = false
	tree.root.size = Vector2i(1280, 720)
	area._fit_screen()


func test_an_upgrade_changes_its_look() -> void:
	var rig := {"id": 1, "x": 8192, "y": 8192, "health": 150, "home": null, "sheltered": false, "enemy": null}
	var looks := {"": ["base", "top"], "extra_plates": ["base_plated", "top"], "double_armor": ["base_armored", "top"], "long_gun": ["base", "top_long"]}
	Looks.models = true
	var shape := RigShape.new(rig)
	for upgrade: String in looks:
		for hurt: String in ["", "_damaged"]:
			shape.show_upgrade(upgrade)
			shape.update(rig.merged({"health": 150 if hurt.is_empty() else 50}, true), 150, true, null, 0)
			var files := [(shape._base.get_child(0) as FinishedModel).path, (shape._top.get_child(0) as FinishedModel).path]
			_check(files == looks[upgrade].map(func(part: String) -> String: return RigShape.MODEL + part + hurt + ".glb")
					and files.all(func(file: String) -> bool: return ResourceLoader.exists(file)), "'%s'%s shows %s" % [upgrade, hurt, files])
	shape.free()
	Looks.models = false
	var plain := RigShape.new(rig)
	var sizes := {}
	for upgrade: String in looks:
		plain.show_upgrade(upgrade)
		sizes[[(plain._base.get_child(0) as Node3D).scale, (plain._top.get_child(1) as Node3D).scale]] = true
	_check(sizes.size() == looks.size(), "the plain shape differs for each too")
	plain.free()


func test_five_crews_share_a_row_in_large_text() -> void:
	var sim := await _rig_run(4)
	for id: int in [4, 5]:
		sim.state.crews = sim.state.crews + [sim._crew(3, 5500 + id * 1500).merged({"id": id, "name": "Slate", "specialist": "gatherer"}, true)]
	# These bring their button, as in the game.
	sim.state["upgrades"] = {"parts": [], "fitted": []}
	_show(sim)
	TextSize.apply(tree, 2.0)
	tree.root.size = Vector2i(640, 360)
	hud.get_node("SafeArea")._fit_screen()
	await _frames()
	var first := _control("Crew1").get_global_rect()
	_check(range(1, 6).all(func(id: int) -> bool: return _control("Crew%d" % id).get_global_rect().position.y == first.position.y), "all five stand in one row")
	_check(_control("Crew5").size.x >= OrderBar.FINGER, "each large enough for a finger")
	var high := hud.orders.size.y
	await _tap(_centre("Crew1"))
	await _frames()
	_check(_control("Crew1").get_global_rect() == first and hud.orders.size.y == high, "nothing moves as one is chosen")
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)
	hud.get_node("SafeArea")._fit_screen()


func _rig_run(count: int) -> FakeSim:
	var sim := _new_paused_run()
	var all := []
	for id in range(1, count + 1):
		all.append({"id": id, "x": 7200 + 500 * (id % 3), "y": 7000 - 500 * (id / 3), "health": 150, "home": null, "sheltered": false, "enemy": null})
		all[-1].merge({"post_x": all[-1].x, "post_y": all[-1].y, "target_x": all[-1].x, "target_y": all[-1].y})
	sim.state["fighters"] = {"metal_cost": 90, "ready_seconds": 10, "most": 6, "ready_at_steps": [], "max_health": 150, "reach": 512,
			"damage_per_second": 15, "wreck_metal": 30, "all": all}
	_show(sim)
	await _frames()
	return sim


func _badge(id: int) -> Vector2:
	return _rigs()._rigs[id].badge._rect_on_screen(_camera).get_center()


func _crew_badge(id: int) -> Vector2:
	return view._crews[id].number._rect_on_screen(_camera).get_center()


func _rigs() -> RigsFeature:
	return screen.get_node("Features").get_children().filter(func(one: Node) -> bool: return one is RigsFeature)[0]


func _show(sim: FakeSim) -> void:
	_sim.advanced.emit(sim.steps)


func _event(event: Dictionary) -> void:
	event["step"] = _sim.step()
	_sim.event_received.emit(event)


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
