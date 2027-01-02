extends "screen_test.gd"
## Tally's lasting upgrades: the pick after a run, the danger of the next one, the list of what the
## player has, and what each did in the report at the end.

const FakeProgress := preload("fake_progress.gd")
const PHONES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360)]

var _kept: FakeProgress


func _turn_on(owned := 0) -> void:
	_kept = FakeProgress.new()
	_kept.own(owned)
	TallyProgress.close()
	TallyProgress.make = func() -> Object: return _kept
	Settings.clear(TallyProgress.SECTION)


func _lose(fall := 4, cause := "big_hit") -> FakeSim:
	var sim := _new_paused_run()
	sim.state["lasting"] = {"upgrades": {}, "familiar_face": null, "passed_on": [], "did": {}}
	_sim.advanced.emit(0)
	_end(sim, fall, cause)
	return sim


func _end(sim: FakeSim, fall: int, cause: Variant) -> void:
	sim.state.merge({"fall": fall, "outcome": "pad_lost"}, true)
	_sim._report([{"type": "run_ended", "step": 90, "outcome": "pad_lost", "fall": fall, "rare_metal": 5,
			"rare_metal_gathered": 30, "lost_to": cause}])


func _page() -> LastingPage:
	return screen._lasting


func _part(name: String) -> Node:
	return _page().find_child(name, true, false)


func _frames() -> void:
	for frame in 3:
		await tree.process_frame


## As if the player had read the page first.
func _read_cards() -> void:
	_page()._shown_at -= TallyProgress.TOO_SOON


func test_nothing_shows_while_it_is_off() -> void:
	var sim := _new_paused_run()
	_end(sim, 4, null)
	await _frames()
	_check(_text("ReportButton") == "Play again" and not _control("ReportUpgrades").visible, "the report is as before")
	_sim.make_sim = func() -> Object: return FakeSim.new()
	hud.report.press_button()
	await _frames()
	_check(_page() == null and _sim._sim != sim and _sim._sim.progress == null, "the next run starts at once, with nothing")


func test_pick_after_a_loss() -> void:
	_turn_on()
	var sim := _lose()
	await _frames()
	_check(_kept.counted == [sim] and not FakeSim.saved.has(SAVE_PATH), "the run is counted, and its save is gone")
	_check(_text("ReportText").begins_with(tr("lasting.cause.big_hit")), "the report says first what ended it: " + _text("ReportText"))
	_check(_text("ReportButton") == tr("lasting.report.pick"), "its button leads to the pick")
	await _tap(_centre("ReportButton"))
	await _frames()
	_check(_part("Title").text == tr("lasting.cause.big_hit"), "what ended the run is the title")
	_check(_part("Ask").text == tr("lasting.ask.lost.1"), "then Tally asks: " + _part("Ask").text)
	_check(_page().find_children("Card_*", "", true, false).size() == 3, "there are three cards")
	_check(tr("lasting.fits") in _part("Card_grace_period").accessibility_name
			and tr("lasting.fits") not in _part("Card_longer_form").accessibility_name, "one of them fits the loss")
	(_part("Card_longer_form") as Button).pressed.emit()
	_check(_kept.state.offer != null, "a double tap on the report picks nothing")
	_read_cards()
	(_part("Card_longer_form") as Button).pressed.emit()
	await _frames()
	_check(_kept.state.upgrades == {"longer_form": 1}, "one press picks")
	_check(_part("Answer").text == tr("lasting.longer_form.picked"), "Tally answers: " + _part("Answer").text)
	_check(_part("Owned_longer_form") != null and _part("Start").has_focus(), "the list has it, and Start comes next")
	_sim.make_sim = func() -> Object: return FakeSim.new()
	_read_cards()
	(_part("Start") as Button).pressed.emit()
	await _frames()
	_check(_page() == null and hud.visible and _sim._sim != sim, "Start begins the next run")
	_check(_sim._sim.progress == _kept and _sim._sim.danger == 0, "with what the player has")


func test_by_keys_alone() -> void:
	_turn_on()
	_lose()
	await _frames()
	hud.report.press_button()
	await _frames()
	_check(_part("Card_grace_period").has_focus(), "the first card has the focus")
	_read_cards()
	await _press_key(KEY_TAB)
	_check(_part("Card_longer_form").has_focus(), "Tab goes to the next")
	await _press_key(KEY_ENTER)
	await _frames()
	_check("longer_form" in _kept.state.upgrades and _part("Start").has_focus(), "Enter picks")
	_part("More").grab_focus()
	await _press_key(KEY_ENTER)
	_check(TallyProgress.danger() == 1 and _part("Less").has_focus(), "the danger can be raised, and the focus is not lost")
	_part("Start").grab_focus()
	_read_cards()
	await _press_key(KEY_ENTER)
	await _frames()
	_check(_page() == null and _sim._sim.danger == 1, "and the run starts with it")


func test_a_double_press_does_not_skip_the_next_page() -> void:
	_turn_on()
	_lose()
	await _frames()
	tree.root.size = Vector2i(360, 640)
	hud.report.press_button()
	await _settled()
	_read_cards()
	var at: Vector2 = _part("Card_grace_period").get_global_rect().get_center()
	await _tap(at)
	await _settled()
	await _tap(_part("Start").get_global_rect().get_center())
	await _press_key(KEY_ENTER)
	_part("Back").pressed.emit()
	await _frames()
	_check(_page() != null and _kept.state.upgrades.size() == 1, "Tally's answer and the danger are still there")
	_read_cards()
	await _tap(_part("Start").get_global_rect().get_center())
	await _frames()
	_check(_page() == null, "later, Start works")
	tree.root.size = Vector2i(1280, 720)


func _settled() -> void:
	for frame in LastingPage.SETTLE_FRAMES + 3:
		await tree.process_frame


## Nobody has touched anything yet, so the page shows its top, and the focus is where the player sees it.
func test_it_opens_at_its_top() -> void:
	for text: float in [1.0, 2.0]:
		TextSize.apply(tree, text)
		for size in PHONES:
			tree.root.size = size
			_turn_on()
			_lose()
			hud.report.press_button()
			await _settled()
			_check_top("the pick at %s, text %s" % [size, text])
			_read_cards()
			(_part("Card_grace_period") as Button).pressed.emit()
			await _settled()
			_check_top("the next run at %s, text %s" % [size, text])
			_page().closed.emit()
			await _frames()
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)


func _check_top(what: String) -> void:
	var seen := _page()._scroll.get_global_rect()
	var first := _page()._content.get_child(0) as Control
	_check(_page()._scroll.scroll_vertical == 0 and seen.grow(1).encloses(first.get_global_rect()), "the first line shows: " + what)
	var focused := tree.root.gui_get_focus_owner()
	_check(focused != null and (focused == _page()._back or seen.intersects(focused.get_global_rect())), "so does the focus: %s: %s" % [what, focused])
	_check(_page()._scroll.follow_focus, "and keys scroll from there")


func test_picking_later() -> void:
	_turn_on()
	var sim := _lose()
	await _frames()
	hud.report.press_button()
	await _frames()
	_check(_part("Back").text == "lasting.later", "going back means later")
	await _press_key(KEY_ESCAPE)
	await _frames()
	_check(_page() == null and _main.screen == screen and _sim._sim == sim, "the report is there again")
	_check(_text("Notice") == tr("lasting.later.about") and _kept.state.offer != null, "the pick waits")
	_check(_text("ReportButton") == tr("lasting.report.pick"), "and the button still leads there")


func test_several_picks() -> void:
	_turn_on()
	_lose()
	_kept.state.picks_waiting = 2
	hud.report.press_button()
	await _frames()
	_check("1 more pick " in _part("Waiting").text, "it says that another waits: " + _part("Waiting").text)
	_read_cards()
	(_part("Card_grace_period") as Button).pressed.emit()
	await _frames()
	_check(_part("Card_longer_form") != null and _part("Waiting") == null, "the next one comes at once")
	_check(_part("Answer").text == tr("lasting.grace_period.picked"), "below the answer to the first")
	(_part("Card_longer_form") as Button).pressed.emit()
	_check("longer_form" not in _kept.state.upgrades, "a double tap does not pick that too")
	_page().closed.emit()
	await _frames()


func test_a_pick_that_is_not_saved() -> void:
	_turn_on()
	_lose()
	hud.report.press_button()
	await _frames()
	_read_cards()
	_kept.refusal = "disk full"
	(_part("Card_grace_period") as Button).pressed.emit()
	await _frames()
	_check(_part("Answer").text == "lasting.file.not_saved" and _part("Card_grace_period") != null, "the player can try again")
	_page().closed.emit()
	await _frames()


func test_a_run_that_cannot_be_counted_keeps_its_save() -> void:
	_turn_on()
	_kept.refusal = "disk full"
	var sim := _new_paused_run()
	_end(sim, 4, "big_hit")
	_check(FakeSim.saved.has(SAVE_PATH), "the save stays, so that the run can count later")
	_kept.refusal = ""
	_sim.save()
	_check(_kept.counted == [sim] and not FakeSim.saved.has(SAVE_PATH), "and it does, as soon as that works")


func test_restart_gives_the_run_up() -> void:
	_turn_on()
	_kept.cause = "given_up"
	var sim := _new_paused_run()
	hud.setup.press_start()
	await _frames()
	_check(_kept.counted == [sim] and not FakeSim.saved.has(SAVE_PATH), "the run counts as given up")
	_check(_part("Title").text == tr("lasting.cause.given_up"), "the page says so")
	_check(_part("Ask").text == tr("lasting.ask.other.1"), "Tally speaks of no claim")
	await _press_key(KEY_ESCAPE)
	await _frames()
	_check(_main.screen is MainMenu, "there is no run to go back to, so the menu opens")
	_main.show_screen(&"region")
	await _frames()
	_find_parts()
	# A run that gives no pick does not stand in the way of the next.
	_turn_on()
	_kept.cause = ""
	sim = _new_paused_run()
	hud.setup.press_start()
	await _frames()
	_check(_page() == null and _sim._sim != sim and _kept.counted == [sim], "without a pick the next run starts at once")


func test_a_saved_run_that_is_replaced() -> void:
	_turn_on()
	_main.show_screen(&"region")
	await _frames()
	_find_parts()
	FakeSim.saved[SAVE_PATH] = {"seed": 5, "steps": 900, "on_land": false, "state": FakeSim.new().state}
	_sim.make_sim = func() -> Object: return FakeSim.new()
	screen.open_with({"new": true, "seed": 7})
	await _frames()
	_check(_kept.counted.size() == 1 and _kept.counted[0].run_seed == 5, "the saved run is counted")
	_check(_page() != null and not FakeSim.saved.has(SAVE_PATH), "its pick comes before the new run")
	_read_cards()
	(_part("Card_grace_period") as Button).pressed.emit()
	await _frames()
	_read_cards()
	(_part("Start") as Button).pressed.emit()
	await _frames()
	_check(_sim._sim.run_seed == 7, "which is on the map that was chosen")


func test_danger() -> void:
	_turn_on(3)
	_kept.state.suggested_danger = 2
	_kept.cause = ""
	_lose(1)
	await _frames()
	_check(_text("ReportButton") == "Play again" and _control("ReportUpgrades").visible, "without a pick, the upgrades are one press away")
	_check(tr("lasting.no_pick") in _text("ReportText"), "and the report says why there is no pick")
	await _tap(_centre("ReportUpgrades"))
	await _frames()
	_check(_part("Chosen").text == "Danger: 0" and _part("Adds").text == tr("lasting.danger.none"), "nothing is set for the player")
	_check("Danger 2" in _part("Suggested").text, "it is only suggested")
	_check(_part("Less").disabled and not _part("More").disabled, "it cannot go below 0")
	for step in 3:
		(_part("More") as Button).pressed.emit()
	_check(_part("Adds").text == "Waves are 30% stronger. Slag holds 30% more rare metal. Each fall brings 1 more piece of slag.",
			"it says what that adds: " + _part("Adds").text)
	_check(_part("More").disabled, "it cannot go above the number of picks")
	_page().closed.emit()
	await _frames()
	_check(_text("ReportButton") == "Play again\nDanger: 3", "the button of the next run says it: " + _text("ReportButton"))
	_sim.make_sim = func() -> Object: return FakeSim.new()
	hud.report.press_button()
	await _frames()
	_check(_page() == null and _sim._sim.danger == 3, "which starts with one press")
	_kept.state.most_danger = 1
	_check(TallyProgress.danger() == 1, "a danger that is no longer allowed goes down")


func test_what_each_did() -> void:
	_turn_on(6)
	_kept.cause = ""
	var sim := _new_paused_run()
	sim.state["people"] = [{"id": 1, "given_name": 1, "family_name": 2, "job": 1, "reason": 1, "habit": 1, "moments": [], "hurt_worst": false, "crew": 1}]
	sim.state["lasting"] = {"upgrades": {}, "familiar_face": {"person": 1, "crew": 1}, "passed_on": ["rally"],
			"did": {"grace_period": 1, "longer_form": 0, "lost_property": 14, "checked_twice": 1, "familiar_face": 212, "handover_notes": 1, "unheard_of": 3}}
	_sim.advanced.emit(0)
	_end(sim, 4, "no_cover")
	var text := _text("ReportText")
	for line: String in ["The packed gun fired 14 times.", tr("lasting.did.grace_period"), "1 piece of slag would", "gathered 212 metal"]:
		_check(line in text, "the report has '%s': %s" % [line, text])
	_check("Flint, with " in text, "the crew did it, and not the person alone")
	_check(tr("lasting.did.longer_form") not in text and "unheard" not in text and "{" not in text, "nothing is said of one that did nothing")
	sim.state.lasting.did = {"grace_period": 0}
	_check(LastingWords.did(sim.state).is_empty(), "and no heading stands alone")


func test_words() -> void:
	_turn_on(6)
	var rules := TallyProgress.rules()
	for upgrade in FakeProgress.ALL:
		var about := LastingWords.about(upgrade, 1, rules)
		_check(LastingWords.has(upgrade) and LastingWords.has(upgrade + ".picked") and not "{" in about and not " 0" in about, "%s has words: %s" % [upgrade, about])
	_check(LastingWords.cause(null) == LastingWords.cause("meteor") and LastingWords.cause(null) == tr("lasting.cause.unknown"), "an unknown cause has words")
	Settings.write(JokeSection.SECTION, JokeSection.JOKES, 0)
	_check(LastingWords.ask("big_hit", 0) == tr("lasting.ask.lost.plain") and LastingWords.ask("won", 1) == tr("lasting.ask.other.plain")
			and LastingWords.picked("grace_period", 1) == tr("lasting.picked"), "without jokes Tally is plain")
	Settings.clear(JokeSection.SECTION)


func test_fits_phones() -> void:
	_turn_on(4)
	_kept.state.suggested_danger = 4
	_kept.state.familiar_face = {"given_name": 1, "family_name": 2}
	_kept.state.upgrades["familiar_face"] = 1
	_kept.state.to_pass_on = ["rally"]
	_lose()
	_kept.state.picks_waiting = 2
	for text: float in [1.0, 2.0]:
		TextSize.apply(tree, text)
		for size in PHONES:
			tree.root.size = size
			await _frames()
			await _check_region("at %s, text %s" % [size, text])
			hud.report.press_button()
			await _check_page("the pick at %s, text %s" % [size, text])
			_page().closed.emit()
			await _frames()
			var offer: Dictionary = _kept.state.offer
			_kept.state.offer = null
			screen._open_lasting(1)
			await _check_page("the next run at %s, text %s" % [size, text])
			_page().closed.emit()
			await _frames()
			_kept.state.offer = offer
	TextSize.apply(tree, 1.0)
	tree.root.size = Vector2i(1280, 720)


func _check_region(what: String) -> void:
	for pick_waits: bool in [true, false]:
		hud.report.offer_upgrades(pick_waits, true)
		for frame in 8:
			await tree.process_frame
		for name: String in ["ReportButton", "ReportUpgrades"]:
			var button := _control(name)
			if button.visible:
				var rect := button.get_global_rect()
				_check(rect.size.y >= 48 and tree.root.get_visible_rect().encloses(rect), "%s is on screen %s: %s" % [name, what, rect])
	hud.report.offer_upgrades(true, true)


func _check_page(what: String) -> void:
	await _settled()
	var area := tree.root.get_visible_rect()
	for part: Control in _page().find_children("*", "Control", true, false):
		if not part.is_visible_in_tree() or not (part is Button or part is Label):
			continue
		var rect := part.get_global_rect()
		_check(rect.position.x >= 0 and rect.end.x <= area.end.x, "%s is not cut off: %s" % [part.name, what])
		_check(not tr(part.text).begins_with("lasting.") and not "{" in part.text, "%s shows words: %s" % [part.text, what])
		if part is Button:
			_check(rect.size.x >= 48 and rect.size.y >= 48, "%s is large enough: %s" % [part.name, what])
			if not part.disabled:
				part.grab_focus()
				await _frames()
				rect = part.get_global_rect()
				_check(rect.intersects(area) and (rect.size.y > area.size.y * 0.6 or area.encloses(rect)), "%s can be reached: %s" % [part.name, what])
		elif part.get_parent() is VBoxContainer and part.get_parent().get_parent() is MarginContainer:
			var card := part.get_parent().get_parent().get_parent() as Control
			_check(card.get_global_rect().grow(0.5).encloses(rect), "%s lies on its card: %s" % [part.text, what])


## A phone with a camera along one edge. What is scrolled out of view does not count.
func test_clear_of_cameras() -> void:
	_turn_on(2)
	_lose()
	hud.report.press_button()
	await _frames()
	var area: SafeArea = _page().get_node("SafeArea")
	area.on_phone = true
	for size: Vector2i in [Vector2i(400, 890), Vector2i(890, 400), Vector2i(360, 640), Vector2i(640, 360)]:
		var side := SIDE_TOP if size.y > size.x else SIDE_LEFT
		var clear := Rect2i(Vector2i.ZERO, size).grow_side(side, -45)
		area.clear_part = func() -> Rect2i: return clear
		tree.root.size = size
		area._fit_screen()
		await _frames()
		var count := 0
		for part: Control in _page().find_children("*", "Control", true, false):
			if not part.is_visible_in_tree() or not (part is Button or part is Label):
				continue
			var rect := part.get_global_rect()
			if _page()._scroll.is_ancestor_of(part):
				rect = rect.intersection(_page()._scroll.get_global_rect())
			if rect.has_area():
				count += 1
				_check(Rect2(clear).encloses(rect), "%s is clear of the camera at %s: %s" % [part.name, size, rect])
		_check(count > 5, "there is something to check at %s" % size)
	_page().closed.emit()
	await _frames()
	tree.root.size = Vector2i(1280, 720)


func test_on_the_menu() -> void:
	_main.show_screen(&"menu")
	_turn_on(2)
	(_main.screen as MainMenu).show_upgrades()
	_find_menu()
	await _frames()
	var menu: MainMenu = _main.screen
	var button: Button = menu.find_child("Upgrades", true, false)
	_check(button.visible, "the menu offers the upgrades")
	button.pressed.emit()
	await _frames()
	var page := menu._page as LastingPage
	_check(page.find_child("Start", true, false) == null, "there they are only shown")
	(page.find_child("More", true, false) as Button).pressed.emit()
	page.closed.emit()
	await _frames()
	_check(menu.find_child("NewRun", true, false).text == "New run\nDanger: 1", "New run says its danger")
	_turn_on()
	menu.show_upgrades()
	_check(not button.visible and not menu.find_child("ProgressProblem", true, false).visible, "without any there is no button")
	for problem: String in ["restored", "damaged", "other_version", "unreadable"]:
		_turn_on()
		_kept.opened = problem
		menu.show_upgrades()
		var label: Label = menu.find_child("ProgressProblem", true, false)
		_check(label.visible and tr(label.text) != label.text, "the menu says that the file is %s" % problem)
