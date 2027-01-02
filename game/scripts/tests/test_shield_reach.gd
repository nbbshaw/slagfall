extends "screen_test.gd"
## What tells a player whether a shield that they place covers the outpost.


class MovingSim:
	extends FakeSim

	func send(sent: Dictionary) -> Array:
		if sent.type == "move_shield" and refusal.is_empty():
			command = sent
			# A new list, because the real simulation never changes a snapshot it has given.
			state.shields = state.shields.map(func(shield: Dictionary) -> Dictionary:
				return shield.merged({"x": sent.x, "y": sent.y}, true) if shield.id == sent.shield else shield)
			return [{"type": "shield_placed", "step": steps, "shield": sent.shield, "x": sent.x, "y": sent.y,
					"ready_at_step": steps + 150}]
		return super(sent)


## Measures the plain look, whatever the game uses.
func open_game() -> void:
	Looks.models = false
	Looks.land = false
	await super()


func test_ring_while_placing() -> void:
	_run(8192)
	_check(view._reach == null, "no ring before a shield is chosen")
	await tree.process_frame
	await tree.process_frame
	await _tap_in_build("BuildShield")
	_check(view._reach != null and view._reach.position.distance_to(Ground.to_world(8192, 8192)) < 0.1, "a new shield shows it, around the outpost")
	orders.clear()
	_check(view._reach == null, "it goes when nothing is placed")
	await _tap(_on_screen(8192, 6000))
	_check(orders.chosen_shield() == 1 and view._reach != null, "so does a shield that can be moved")
	_sim.start(1)
	await tree.process_frame
	_check(view._reach == null, "a new run starts without it")


func test_a_place_is_looked_at_before_it_is_paid_for() -> void:
	var sim := _run(8192)
	sim.state["buildings"] = {"kinds": [], "placed": [{"id": 1, "kind": "shed", "x": 12000, "y": 12000, "width": 2, "depth": 2,
			"tile_x": 46, "tile_y": 46, "health": 60, "max_health": 60, "ready_at_step": 0, "refund": 20}]}
	_sim.advanced.emit(sim.steps)
	# So that no panel lies over the places.
	_camera.look_at_ground(Ground.to_world(10000, 11000))
	await tree.process_frame
	var placer: NewShieldFeature = orders.shield_placer
	orders.toggle_new_shield()
	_check(_text("BuildShieldHere") == "Build here\n%d + ◆%d" % [sim.state.shield_metal_cost, sim.state.shield_rare_metal_cost], "the button has the price: " + _text("BuildShieldHere"))
	_check("Inside the ring" in _words() and (_control("BuildShieldHere") as Button).disabled, "it says what to do first: " + _words())
	await _tap(_on_screen(12000, 12000))
	_check("outpost is not under this shield" in _words() and "covers 1 building" in _words(), "a place says what it covers: " + _words())
	_check(placer._preview.label.text == "Misses the outpost" and sim.command.is_empty(), "so does the map, and nothing is paid")
	await _tap(_on_screen(8192, 7600))
	_check("It would cover the outpost" in _words() and placer._preview.label.text == "Covers the outpost", "another tap moves it: " + _words())
	_check(placer._preview.position.distance_to(Ground.to_world(8192, 7600)) < 1.0, "to where the tap was")
	for step: Vector2 in [Vector2(2, 11), Vector2(2, 11)]:
		placer._shown_at -= PlacingFeature.TOO_SOON
		await _tap(_on_screen(8192, 7600) + step)
		_check(sim.command.is_empty() and orders.choice == Orders.Choice.NEW_SHIELD, "a tap close by pays nothing either")
		_check(_on_screen(placer.spot.x, placer.spot.y).distance_to(_on_screen(8192, 7600) + step) < 1.5, "but moves it there")
	await _move_mouse(_on_screen(8192, 7600))
	orders.clear()
	orders.toggle_new_shield()
	await _move_mouse(_on_screen(8192, 7600))
	_look_at_preview()
	await _tap(_on_screen(8192, 7600))
	_check(sim.command.is_empty(), "nor does a finger where a mouse left the preview")
	orders.clear()
	_check(placer._preview == null and not _control("NewShieldPanel").visible, "it goes when nothing is placed")
	for case: Array in [[12000, 12000, false], [8192, 7600, true]]:
		sim.command = {}
		orders.toggle_new_shield()
		await _move_mouse(_on_screen(case[0], case[1]))
		_look_at_preview()
		await _click(_on_screen(case[0], case[1]))
		_check((sim.command.get("type") == "build_shield") == case[2], "one click builds only over the outpost: %s %s" % [case, sim.command])
		orders.clear()


## Nothing that a tap does may drop the choice while the shield is not built.
func test_a_shield_that_cannot_be_paid_stays_chosen() -> void:
	var sim := _run(8192)
	var placer: NewShieldFeature = orders.shield_placer
	for case: Array in [[59, 30, "You lack 1 metal."], [60, 28, "You lack 2 rare metal."], [0, 0, "You lack 60 metal and 30 rare metal."]]:
		sim.state.merge({"metal": case[0], "rare_metal": case[1]}, true)
		_sim.advanced.emit(sim.steps)
		orders.toggle_new_shield()
		_check(case[2] in _words(), "it says at once what is missing: " + _words())
		await _tap(_on_screen(8192, 7600))
		_check(case[2] in _words() and "It would cover" in _words(), "and at a place: " + _words())
		_check((_control("BuildShieldHere") as Button).disabled, "the button is greyed out")
		await _tap(_centre("BuildShieldHere"))
		await _move_mouse(_on_screen(8192, 7600))
		await _click(_on_screen(8192, 7600))
		_check(sim.command.is_empty() and orders.choice == Orders.Choice.NEW_SHIELD and not placer.spot.is_empty(), "no press drops it")
		orders.clear()
	orders.toggle_new_shield()
	await _tap(_on_screen(8192, 7600))
	sim.state.merge({"metal": 60, "rare_metal": 30}, true)
	_sim.advanced.emit(sim.steps)
	_check(not "lack" in _words() and not (_control("BuildShieldHere") as Button).disabled, "once it can be paid, it can be built: " + _words())
	sim.refusal = "not_seen"
	await _tap(_centre("BuildShieldHere"))
	_check(sim.command.type == "build_shield" and orders.choice == Orders.Choice.NEW_SHIELD, "a refused one stays for another try")
	sim.refusal = ""
	await _tap(_centre("BuildShieldHere"))
	_check(orders.choice == Orders.Choice.NOTHING, "a built one ends the choice")


func test_the_place_for_a_shield_fits_every_phone() -> void:
	var sim := _run(8192)
	sim.state.merge({"metal": 210, "rare_metal": 90, "shield_metal_cost": 210, "shield_rare_metal_cost": 90}, true)
	_sim.advanced.emit(sim.steps)
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	for case: Array in [[1.0, 0], [1.0, 45], [2.0, 0], [2.0, 45]]:
		var factor: float = case[0]
		TextSize.apply(tree, factor)
		for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
			# A camera at one edge.
			var strip := Vector2i(0, case[1]) if size.y > size.x else Vector2i(case[1], 0)
			area.clear_part = func() -> Rect2i: return Rect2i(strip, size - strip)
			tree.root.size = size
			area._fit_screen()
			orders.clear()
			orders.new_shield_warning = tr("power.costs_all").format({"times": 1.5})
			orders.toggle_new_shield()
			orders.pick({"kind": "place", "id": 0, "x": 12000, "y": 12000})
			for frame in 14:
				await tree.process_frame
			var scroll := _control("OrderScroll") as ScrollContainer
			var needed := _control("OrderPanels").get_combined_minimum_size().y
			_check(factor > 1.0 or scroll.size.y >= needed, "nothing scrolls at %s: %d of %d" % [case + [size], scroll.size.y, needed])
			var words := _control("NewShieldPanel").find_child("WordsPanel", true, false) as Control
			_check(size.x < size.y and factor > 1.0 or is_equal_approx(words.global_position.y, _control("BuildShieldHere").global_position.y),
					"the button is beside the words at %s, %s" % [size, case])
			for part: String in ["BuildShieldHere", "Cancel"]:
				_scroll_to(_control(part))
				await tree.process_frame
				_check(_row_of(_control(part)).get_global_rect().grow(1).encloses(_control(part).get_global_rect()), "%s can be reached at %s, %s" % [part, size, case])
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()
	tree.root.size = Vector2i(1280, 720)


## The rules allow a run that starts without any.
func test_the_first_shield() -> void:
	var sim := _run(8192)
	sim.state.shields = []
	_sim.advanced.emit(sim.steps)
	orders.toggle_new_shield()
	orders.pick({"kind": "place", "id": 0, "x": 8192, "y": 7600})
	_check("It would cover the outpost" in _words(), "its reach is known too: " + _words())
	orders.clear()


## However slowly the mouse gets to a place, one click pays only if it rested there.
func test_a_mouse_on_its_way_has_seen_nothing() -> void:
	var sim := _run(8192)
	var placer: NewShieldFeature = orders.shield_placer
	orders.toggle_new_shield()
	var from := _on_screen(12000, 12000)
	var to := _on_screen(8192, 7600)
	await _move_mouse(from)
	_look_at_preview()
	var steps := ceili(from.distance_to(to) / 8.0)
	for step in range(1, steps + 1):
		await _move_mouse(from.lerp(to, float(step) / steps))
		# As if each step took a frame at 60 a second.
		placer._came_at -= 16
	await _click(to)
	_check(sim.command.is_empty(), "a click on arrival only marks the place: %s" % sim.command)
	orders.clear()


func _words() -> String:
	return (_control("NewShieldPanel").find_child("PlacingWords", true, false) as Label).text


func test_words_when_the_outpost_is_left_open() -> void:
	var sim := _run(7600)
	_move(8300)
	_check(not _warned(), "a move inside the ring says nothing")
	_move(4000)
	_check(_warned(), "moving the last shield away is said: " + hud.notice._text.text)
	_move(5000)
	_check(not _warned(), "but only once")
	_move(8300)
	sim.refusal = "not_calm"
	_move(4000)
	_check(not _warned(), "a refused move says why it was refused")


func test_another_shield_still_covers_it() -> void:
	var sim := _run(7600)
	sim.state.shields = sim.state.shields + [sim._shield(2, 8192, 8000)]
	_sim.advanced.emit(sim.steps)
	_move(4000)
	_check(not _warned(), "nothing is said while another shield covers it")


## A run with a shield at this `y`, straight behind the outpost.
func _run(y: int) -> FakeSim:
	_sim.make_sim = func() -> Object: return MovingSim.new()
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	var sim: FakeSim = _sim._sim
	sim.state.shields = [sim._shield(1, 8192, 6000 if y == 8192 else y)]
	sim.state.merge({"metal": 60, "rare_metal": 30}, true)
	_sim.advanced.emit(sim.steps)
	return sim


func _move(y: int) -> void:
	hud.notice.hide()
	orders.command_given.emit({"type": "move_shield", "shield": 1, "x": 8192, "y": y})


func _warned() -> bool:
	return hud.notice.is_visible_in_tree() and TranslationServer.translate("screen.shield.leaves_outpost") in hud.notice._text.text
