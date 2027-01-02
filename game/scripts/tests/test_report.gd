extends "screen_test.gd"
## What the player is told after a fall and at the end of a run.


func test_report() -> void:
	var sim := _new_paused_run()
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 1, "ends_at_step": 9})
	_sim.event_received.emit({"type": "shield_held", "step": 1, "shield": 1, "zone": 1, "x": 0, "y": 0, "size": 1,
			"damage": 35, "health": 65})
	_sim.event_received.emit({"type": "crew_hurt", "step": 2, "crew": 1, "zone": 2, "x": 0, "y": 0, "size": 3,
			"damage": 120, "health": 0, "cover": "setting_up", "shield": 1})
	_sim.event_received.emit({"type": "pad_damaged", "step": 2, "zone": 3, "x": 0, "y": 0, "size": 2,
			"damage": 30, "health": 70, "cover": "none", "shield": null})
	_sim.event_received.emit({"type": "crew_saved", "step": 2, "crew": 2, "reason": "shield", "shield": 1, "zone": 3,
			"x": 0, "y": 0, "size": 2})
	_sim.event_received.emit({"type": "crew_saved", "step": 2, "crew": 3, "reason": "shelter", "shield": null, "zone": 3,
			"x": 0, "y": 0, "size": 2})
	_check(not _control("ReportPanel").visible, "the report waits for the fall to end")
	_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "salvage", "fall": 1, "ends_at_step": 9})
	_check(_control("ReportPanel").visible, "each fall ends with a report")
	var report := _text("ReportText")
	_check("Flint was knocked out by large slag: the shield there was still setting up." in report, "it says why a crew was hurt")
	_check("The outpost lost 30 health to medium slag: no shield reached that far." in report, "it says why the pad was hit")
	_check("Shields saved Ember." in report, "it says what shields saved")
	_check("Sheltering saved Rook." in report, "it does not credit a shield for a sheltered crew")
	_check("stopped 1 piece" in report, "it says what shields did")
	_check("2 losses" in _text("ReportTitle"), "its title sums it up")
	orders.toggle_crew(1)
	sim.command = {}
	for frame in 2:
		await tree.process_frame
	await _tap(_centre("ReportScroll"))
	await _tap(_centre("Phase"))
	_check(sim.command.is_empty(), "taps on the panels do not reach the map")
	orders.clear()
	await tree.process_frame
	await tree.process_frame
	# The order above may have shrunk it to its title, to show the outpost.
	hud.report.open(true)
	await tree.process_frame
	await _tap(_centre("ReportButton"))
	_check(not _control("ReportPanel").visible, "the report can be closed")

	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 2, "ends_at_step": 9})
	_sim.event_received.emit({"type": "shield_failed", "step": 1, "shield": 1, "zone": 1, "x": 0, "y": 0, "size": 2,
			"damage": 20})
	tree.root.size = Vector2i(640, 360)
	await tree.process_frame
	_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "salvage", "fall": 2, "ends_at_step": 9})
	_check("shield broke" in _text("ReportText"), "a broken shield counts as a loss")
	_check(not _control("ReportText").is_visible_in_tree(), "a low screen starts with one line")
	for width: int in [800, 640]:
		tree.root.size = Vector2i(width, 360)
		for frame in 3:
			await tree.process_frame
		_check(_control("ReportPanel").size.y < 90, "the closed report stays low at %d wide, not %d" % [width, _control("ReportPanel").size.y])
		for part: String in ["ReportPanel", "Pause", "Crews", "Shelter", "BuildShield"]:
			_check(not _control(part).is_visible_in_tree()
					or Rect2(0, 0, width, 360).encloses(_control(part).get_global_rect()),
					"%s stays on a screen %d wide, not at %s" % [part, width, _control(part).get_global_rect()])
	await _tap(_centre("ReportButton"))
	_check(_control("ReportText").is_visible_in_tree(), "the line opens into the report")
	await _test_report_scrolls()
	tree.root.size = Vector2i(1280, 720)
	await tree.process_frame

	_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "warning", "fall": 3, "ends_at_step": 9})
	for hit: Array in [[20, "broken"], [20, "broken"], [10, "none"]]:
		_sim.event_received.emit({"type": "pad_damaged", "step": 3, "zone": 3, "x": 0, "y": 0, "size": 1,
				"damage": hit[0], "health": 0, "cover": hit[1], "shield": null})
	_sim.event_received.emit({"type": "crew_hurt", "step": 3, "crew": 1, "zone": 2, "x": 0, "y": 0, "size": 1,
			"damage": 5, "health": 95, "cover": "none", "shield": null})
	sim.state.outcome = "pad_lost"
	_sim.set_paused(false)
	_sim.event_received.emit({"type": "run_ended", "step": 4, "outcome": "pad_lost", "fall": 3, "rare_metal": 4,
			"rare_metal_gathered": 13})
	var end := _text("ReportText")
	_check("score is the rare metal you kept: 4, of 13" in end, "the end shows the score")
	_check("Fall 1 took 30 health from the outpost: no shield reached that far." in end, "the end remembers earlier falls")
	_check("Fall 2" not in end, "it leaves out a fall that did not hurt the pad")
	_check("Fall 3 took 50 health from the outpost: the shield there was already broken, and no shield reached that far."
			in end, "it adds up what one fall did, with each reason once")
	_check("The outpost lost" not in end and "Flint lost 5" in end, "it tells the rest of the last fall once")
	_check("lost in fall 3" in _text("ReportTitle"), "the end says how the run went")
	_check(_sim.paused, "the run stops at its end")
	await _press_key(KEY_SPACE)
	_check("over" in _text("Notice"), "Pause after the end says why it does nothing")
	await tree.process_frame
	await _tap(_centre("ReportButton"))
	_check(not _control("ReportPanel").visible and _sim.waits_for_order, "Play again starts a new run")
	_sim.event_received.emit({"type": "run_ended", "step": 4, "outcome": "survived", "fall": 6, "rare_metal": 4,
			"rare_metal_gathered": 13})
	_check("never hurt" in _text("ReportText"), "a new run forgets the last one's losses")
	_sim.start(1)
	_sim.set_paused(true)


func _test_report_scrolls() -> void:
	hud.report.show_report("Fall 2", "One line.\n".repeat(20), false)
	var scroll: ScrollContainer = _control("ReportScroll")
	hud.report.open(true)
	for frame in 3:
		await tree.process_frame
	var place := _camera.position
	# Lets the engine treat this computer as one with a touch screen.
	Input.emulate_touch_from_mouse = true
	var from := scroll.get_global_rect().get_center()
	await _touch(0, from, true)
	for move in range(1, 6):
		await _slide(0, from + Vector2(0, -8 * move), Vector2(0, -8))
	await _touch(0, from + Vector2(0, -40), false)
	Input.emulate_touch_from_mouse = false
	_check(scroll.scroll_vertical > 0, "a finger scrolls the report")
	_check(_camera.position == place, "scrolling the report leaves the map alone")


func test_report_grows_with_its_words() -> void:
	_new_paused_run()
	tree.root.size = Vector2i(1280, 720)
	hud.report.show_report("Fall 1", "One line for every piece of slag.\n".repeat(7).strip_edges(), false)
	for frame in 4:
		await tree.process_frame
	var scroll: ScrollContainer = _control("ReportScroll")
	_check(scroll.size.y >= _control("ReportText").size.y, "a usual report shows whole on a large screen")
	hud.report.show_report("Fall 1", "One line.", false)
	for frame in 4:
		await tree.process_frame
	_check(scroll.size.y < 60, "and a short one takes little room")


func test_report_of_blasts_on_shields() -> void:
	_new_paused_run()
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 1, "ends_at_step": 9})
	var event := {"type": "shield_took_blast", "step": 1, "shield": 1, "zone": 1, "x": 0, "y": 0, "size": 1,
			"damage": 15, "health": 30}
	_sim.event_received.emit(event)
	event = event.merged({"zone": 2, "size": 2, "damage": 30, "health": 0}, true)
	_sim.event_received.emit(event)
	_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "salvage", "fall": 1, "ends_at_step": 9})
	var report := _text("ReportText")
	_check("Shields lost 45 health to slag that landed beside them." in report, "it says what blasts cost the shields")
	_check("A shield broke when medium slag landed beside it." in report, "it says why a shield broke")
	_check("1 loss" in _text("ReportTitle"), "a broken shield is a loss, and a cost is not")
	_check(not "stopped" in report, "slag that landed was not stopped")


## Enemies can also break a storehouse after the report. That counts for the next one.
func test_report_of_a_storehouse_that_blew_up() -> void:
	_new_paused_run()
	var hurt := {"type": "explosion_hurt_crew", "step": 1, "building": 3, "crew": 1, "x": 0, "y": 0, "damage": 30, "health": 70}
	var broke := {"type": "explosion_hurt_shield", "step": 1, "building": 3, "shield": 1, "x": 0, "y": 0, "damage": 30, "health": 0}
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 1, "ends_at_step": 9})
	_sim.event_received.emit(hurt)
	_sim.event_received.emit(broke)
	_sim.event_received.emit({"type": "phase_started", "step": 3, "phase": "salvage", "fall": 1, "ends_at_step": 9})
	_check("A shield broke as a storehouse blew up." in _text("ReportText"), "the report says why the shield broke")
	_check("1 loss" in _text("ReportTitle"), "a crew that is only hurt is no loss")
	_sim.event_received.emit(hurt.merged({"step": 4, "health": 0}, true))
	_sim.event_received.emit({"type": "phase_started", "step": 9, "phase": "calm", "fall": 2, "ends_at_step": 19})
	_sim.event_received.emit({"type": "phase_started", "step": 19, "phase": "warning", "fall": 2, "ends_at_step": 29})
	_sim.event_received.emit({"type": "phase_started", "step": 29, "phase": "salvage", "fall": 2, "ends_at_step": 39})
	var report := _text("ReportText")
	_check("was knocked out as a storehouse blew up." in report, "what happened after a report is in the next one")
	_check("1 loss" in _text("ReportTitle"), "and the shield is not in it again")


## The bar beside a long report must not take room from the words. In a run at 412 by 915 that
## wrapped them again and again within one frame, until the game ran out of memory and closed.
func test_the_bar_leaves_the_words_their_width() -> void:
	_new_paused_run()
	var words: Control = _control("ReportScroll").get_child(0)
	var widths := []
	for length: int in [1, 60]:
		hud.report.show_report("Fall 2", "One line.\n".repeat(length), false)
		for frame in 4:
			await tree.process_frame
		widths.append(words.size.x)
	_check(widths[0] == widths[1], "the words are as wide with a bar as without: %s" % [widths])
	hud.report.hide()


func test_rare_metal_has_its_symbol_wherever_it_counts() -> void:
	var sim := _new_paused_run()
	sim.state.rare_metal = 48
	_sim.advanced.emit(sim.steps)
	_check("Score ◆48" in hud.status._stores.text, "the count says that it is the score: " + hud.status._stores.text)
	_check("◆" in _text("Treat") and "◆" in _text("BuildShield"), "prices have it too")
	# A phone's own fonts may draw it in another way, or not at all.
	var fonts: Array[Font] = [ThemeDB.fallback_font]
	fonts.append_array(ThemeDB.fallback_font.fallbacks)
	_check(fonts.any(func(font: Font) -> bool: return font.has_char("◆".unicode_at(0))), "the game brings the symbol itself")


func test_it_says_early_that_rare_metal_is_the_score() -> void:
	var sim := _new_paused_run()
	_sim.event_received.emit({"type": "phase_started", "step": 0, "phase": "warning", "fall": 1, "ends_at_step": 9, "calm": null})
	_sim.event_received.emit({"type": "phase_started", "step": 0, "phase": "salvage", "fall": 1, "ends_at_step": 9, "calm": null})
	_check(_text("ReportText").begins_with("The ◆ rare metal you keep is your score."), "the first report: " + _text("ReportText"))
	_sim.event_received.emit({"type": "phase_started", "step": 0, "phase": "warning", "fall": 2, "ends_at_step": 9, "calm": null})
	_sim.event_received.emit({"type": "phase_started", "step": 0, "phase": "salvage", "fall": 2, "ends_at_step": 9, "calm": null})
	_check("your score" not in _text("ReportText"), "later ones don't repeat it")
	hud.report.hide()
	hud.notice.hide()
	tree.root.size = Vector2i(640, 360)
	for fall: int in [1, 2]:
		_sim.event_received.emit({"type": "phase_started", "step": 0, "phase": "salvage", "fall": fall, "ends_at_step": 9, "calm": null})
		for i in 4:
			await tree.process_frame
		_check(hud.notice.visible == (fall == 1), "a message says it where the first report shows only its title, fall %d" % fall)
		hud.notice.hide()
	hud.report.hide()
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		_sim.advanced.emit(sim.steps)
		for i in 5:
			await tree.process_frame
		hud.notice.hide()
		var line := hud.status._stores.get_global_rect()
		await _tap(line.get_center())
		_check(hud.notice.visible and "your score" in _text("Notice"), "a touch on the count says it at %s" % size)
		_check(sim.command.is_empty(), "the map under it gets no order")
		hud.notice.hide()
		await _tap(hud.status.phase.get_global_rect().position + Vector2(5, 2))
		_check(not hud.notice.visible, "the clock above it says nothing at %s" % size)
		await _touch(0, line.get_center(), true)
		await _slide(0, line.get_center() + Vector2(0, 40), Vector2(0, 40))
		await _touch(0, line.get_center() + Vector2(0, 40), false)
		_check(not hud.notice.visible, "a finger that scrolls there says nothing at %s" % size)


func test_the_last_salvage_says_that_it_is_over() -> void:
	var sim := _new_paused_run()
	sim.state.merge({"phase": "salvage", "fall": sim.state.last_fall}, true)
	_sim.advanced.emit(sim.steps)
	_check(_text("Phase").begins_with("The last slag is down. You made it."), "nothing is left to fear: " + _text("Phase"))
	_check(hud.status.short_phase().begins_with("You made it"), "also in short: " + hud.status.short_phase())
	_check("Stop the wave" in _last_phase({"waves": {"here": {}, "coming": null, "phase_waits_until_step": null}}), "but not with a wave there")
	for stage: String in ["clear", "secure"]:
		_check("You made it" not in _last_phase({"stages": {"stage": stage}}), "nor in a region that is still at " + stage)
	_check("You made it" in _last_phase({"stages": {"stage": "settle"}}), "but in one that has passed its last stand")
	_check("You made it" not in _last_phase({"fall": 1}), "nor before the last fall")


func _last_phase(changes: Dictionary) -> String:
	hud.status.show_snapshot(_sim.snapshot().merged(changes, true), 10)
	return _text("Phase")
