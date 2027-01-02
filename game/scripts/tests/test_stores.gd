extends "screen_test.gd"
## The list of everything that is stored.


func _stocked_run() -> FakeSim:
	var sim := _new_paused_run()
	var gun := {"kind": "ground_gun", "width": 2, "depth": 2, "price": {"metal": 60, "rare_metal": 0}, "build_seconds": 5,
			"setup_seconds": 10, "max_health": 60, "damage_per_size": 20, "reach": 2560, "damage_per_second": 10,
			"powder": {"goods": "powder", "goods_each": 5, "damage_per_second": 20}}
	var shop := {"kind": "powder_workshop", "width": 2, "depth": 2, "price": {"metal": 40, "rare_metal": 0},
			"build_seconds": 5, "max_health": 60, "damage_per_size": 20}
	sim.state.buildings = {"kinds": [gun, shop], "placed": [_building(2, "powder_workshop", {}),
			_building(3, "ground_gun", {"setup_steps_left": 0, "powder": {"on": true, "loaded": true}}),
			_building(4, "ground_gun", {"setup_steps_left": 0, "powder": {"on": true, "loaded": false}}),
			_building(5, "ground_gun", {"setup_steps_left": 0, "powder": {"on": false, "loaded": false}}),
			_building(6, "ground_gun", {"setup_steps_left": 9, "powder": {"on": true, "loaded": false}})]}
	sim.state.chains = {"deposits": [], "belts": [], "pad": [{"goods": "powder", "count": 12, "holds": 20}], "works": [
			{"building": 2, "makes": "powder", "state": "working", "lacks": null, "stocks": [
				{"goods": "sulphur", "count": 3, "holds": 10}, {"goods": "powder", "count": 2, "holds": 10}]}]}
	_sim.advanced.emit(sim.steps)
	return sim


func _shown(called: String) -> bool:
	return _control(called).is_visible_in_tree()


func _building(id: int, kind: String, more: Dictionary) -> Dictionary:
	var extra := {} if more.is_empty() else {"carried_by": null, "target": null}
	return {"id": id, "kind": kind, "x": 8000 + id * 800, "y": 11000, "width": 2, "depth": 2, "health": 60,
			"max_health": 60, "ready_at_step": 0, "refund": 10}.merged(extra).merged(more)


func test_a_press_on_the_stores_lists_all() -> void:
	var sim := _stocked_run()
	for frame in 4:
		await tree.process_frame
	_check(_text("Goods").ends_with("›"), "the line shows that there is more: " + _text("Goods"))
	await _tap(_centre("Goods"))
	_check(_shown("StoresPanel"), "a press opens it")
	var words := _text("StoresList")
	for line: String in ["Outpost: Powder 12/20", "Powder there loads 1 gun.", "Powder workshop: Sulphur 3/10, Powder 2/10",
			"Ground gun 1: loaded, 2× damage for this wave", "Ground gun 2: next wave takes 5 powder for 2× damage", "Ground gun 3: Powder switched off",
			"Ground gun 4: not ready to shoot", "Powder makes guns hit machines 2× as hard.", "is your score"]:
		_check(line in words, "%s is in: %s" % [line, words])
	sim.state.chains.pad[0].count = 4
	_sim.advanced.emit(sim.steps)
	_check("Powder there loads 0 guns." in _text("StoresList"), "it follows what changes: " + _text("StoresList"))
	(_control("CloseStores") as Button).pressed.emit()
	_check(not _shown("StoresPanel"), "and closes")
	hud.status.stores_pressed.emit()
	_sim.event_received.emit({"type": "phase_started", "step": sim.steps, "phase": "warning", "fall": 2, "ends_at_step": 999})
	_check(not _shown("StoresPanel"), "a warning closes it too")


func test_without_goods_it_explains_rare_metal() -> void:
	_new_paused_run()
	await tree.process_frame
	await _tap(_centre("Stores"))
	_check(_text("Notice") == tr("screen.rare_metal") and not _shown("StoresPanel"), "only the score: " + _text("Notice"))


func test_it_fits_small_phones() -> void:
	_stocked_run()
	for spec: Array in [[Vector2i(360, 640), 1.0], [Vector2i(640, 360), 1.0], [Vector2i(916, 411), 1.0], [Vector2i(360, 640), 2.0], [Vector2i(640, 360), 2.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		_control("StoresPanel").hide()
		hud.status.stores_pressed.emit()
		for frame in 8:
			await tree.process_frame
		var panel := _control("StoresPanel").get_global_rect()
		_check(panel.position.x >= 0.0 and panel.end.x <= spec[0].x, "%s at %d%%: %s" % [spec[0], spec[1] * 100, panel])
		_check(hud._top.get_global_rect().intersects(Rect2(panel.position, Vector2(panel.size.x, 40.0))), "it opens in sight: %s in %s" % [panel, hud._top.get_global_rect()])
		_check(hud._top.get_global_rect().end.y <= hud.orders.get_global_rect().position.y, "the bar stays free")
	TextSize.apply(tree, 1.0)


func test_keys_open_and_close_it() -> void:
	_stocked_run()
	await _press_key(KEY_BACKSLASH)
	_check(_shown("StoresPanel"), "a key opens it")
	await _press_key(KEY_BACKSLASH)
	_check(not _shown("StoresPanel"), "and closes it")
	await _tap(_centre("Crew1"))
	await _press_key(KEY_BACKSLASH)
	await _press_key(KEY_ESCAPE)
	_check(not _shown("StoresPanel") and orders.chosen_crew() == 1, "the cancel key closes only the list")
	await _press_key(KEY_ESCAPE)
	_check(orders.chosen_crew() == 0, "and then lets go of the crew")


func test_keys_scroll_it() -> void:
	_stocked_run()
	for spec: Array in [[Vector2i(360, 640), 2.0], [Vector2i(640, 360), 1.0], [Vector2i(640, 360), 2.0]]:
		tree.root.size = spec[0]
		TextSize.apply(tree, spec[1])
		_control("StoresPanel").hide()
		await _press_key(KEY_BACKSLASH)
		for frame in 10:
			await tree.process_frame
		var from := hud._top.scroll_vertical
		var end := func() -> float: return _control("StoresPanel").get_global_rect().end.y - hud._top.get_global_rect().end.y
		for press in 30:
			await _press_key(KEY_PAGEDOWN)
		await tree.process_frame
		_check(end.call() <= 1.0, "its last line comes into view at %s: %s below" % [spec, end.call()])
		for press in 30:
			await _press_key(KEY_PAGEUP)
		_check(hud._top.scroll_vertical <= from, "and it goes back up")
	TextSize.apply(tree, 1.0)
