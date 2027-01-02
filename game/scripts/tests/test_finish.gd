extends "screen_test.gd"
## The button that ends a run once nothing more can happen to the outpost.


func _won_run(rare: int) -> FakeSim:
	var sim := _new_paused_run()
	sim.state.merge({"phase": "salvage", "fall": sim.state.last_fall, "can_finish": true}, true)
	for pile: Dictionary in sim.state.piles:
		pile.rare_metal = 0
	sim.state.piles[0].rare_metal = rare
	_sim.advanced.emit(sim.steps)
	return sim


func _feature() -> FinishFeature:
	return screen.find_children("*", "FinishFeature", true, false)[0]


func test_it_shows_only_when_allowed() -> void:
	var sim := _won_run(69)
	for frame in 3:
		await tree.process_frame
	_check(_control("FinishRun").is_visible_in_tree(), "it shows once the run is safe")
	_check(not _control("CallProvingFall").visible, "never beside the other one")
	_check(not hud.status.get_global_rect().intersects(_control("FinishRun").get_global_rect()), "it covers no words")
	orders.toggle_crew(1)
	_check(_control("FinishRun").visible, "also while a crew is chosen")
	sim.state.erase("can_finish")
	_sim.advanced.emit(sim.steps)
	_check(not _control("FinishRun").visible, "and goes when it is not allowed")


func test_it_takes_two_presses() -> void:
	var sim := _won_run(69)
	for frame in 3:
		await tree.process_frame
	await _tap(_centre("FinishRun"))
	_check(sim.command.is_empty() and "◆69" in _text("Notice"), "the first press says what is left: " + _text("Notice"))
	await _tap(_centre("FinishRun"))
	_check(sim.command.is_empty(), "a double press does not end it")
	_feature()._asked_at -= StagesFeature.TOO_SOON
	await _tap(_centre("FinishRun"))
	_check(sim.command.get("type") == "finish_run", "the second press does: %s" % sim.command)


func test_it_says_that_the_region_is_lost() -> void:
	_won_run(69)
	var feature := _feature()
	feature._snapshot = feature._snapshot.merged({"stages": {"stage": "clear"}})
	_check(feature._question().begins_with(tr("finish.question.not_taken")) and "◆69" in feature._question(),
			"one that was never secured, and still what is left: " + feature._question())
	feature._snapshot.stages.stage = "settle"
	_check(not tr("finish.question.not_taken") in feature._question(), "not one that is taken")


func test_it_works_by_key() -> void:
	var sim := _won_run(0)
	for frame in 3:
		await tree.process_frame
	await _press_key(KEY_QUOTELEFT)
	_check(_text("Notice") == tr("finish.question.nothing"), "it says that nothing is left: " + _text("Notice"))
	_feature()._asked_at -= StagesFeature.TOO_SOON
	await _press_key(KEY_QUOTELEFT)
	_check(sim.command.get("type") == "finish_run", "and ends it")
	sim.state.erase("can_finish")
	_sim.advanced.emit(sim.steps)
	await _press_key(KEY_QUOTELEFT)
	_check(_text("Notice") == tr("keys.no_run_order"), "otherwise it says why not")


func test_the_question_leaves_the_button_free() -> void:
	tree.root.size = Vector2i(360, 640)
	TextSize.apply(tree, 2.0)
	_won_run(69)
	for frame in 12:
		await tree.process_frame
	await _tap(_centre("FinishRun"))
	for frame in 12:
		await tree.process_frame
	var button := _control("FinishRun").get_global_rect()
	_check(hud.notice.visible and not hud.notice.get_global_rect().intersects(button), "the message is beside %s, at %s" % [button, hud.notice.get_global_rect()])
	TextSize.apply(tree, 1.0)
