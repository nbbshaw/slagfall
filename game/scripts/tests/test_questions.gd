extends "screen_test.gd"
## The card for the audit.

const PHONES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360)]
const VOTE := {"question": "house_vote", "rules": [
	{"answer": "walls_first", "crew": 3, "shield_metal_cost": 45, "shield_rare_metal_cost": 20, "treatment_cost": 45},
	{"answer": "medicine_first", "crew": 2, "shield_metal_cost": 75, "shield_rare_metal_cost": 40, "treatment_cost": 15}]}
const AUDIT := {"question": "audit", "stake_metal": 60, "first_fall": 4, "last_fall": 5}
const RUNNING := {"state": "running", "first_fall": 4, "last_fall": 5}


func test_a_first_run_has_no_questions() -> void:
	var sim := _new_paused_run()
	_ask(sim, AUDIT)
	_event({"type": "question_asked", "question": "audit", "ends_at_step": 9})
	_check(not _card().visible, "a player's first run has no card")
	_event({"type": "run_ended", "outcome": "pad_lost", "fall": 2, "rare_metal": 0, "rare_metal_gathered": 0})


func test_nothing_shows_while_questions_are_off() -> void:
	_new_paused_run()
	_check(not _card().visible, "no card without questions")


func test_the_house_vote_has_no_card() -> void:
	var sim := _new_paused_run()
	_ask(sim, VOTE)
	for event: Dictionary in [{"type": "question_asked", "question": "house_vote", "ends_at_step": 9},
			{"type": "question_lapsed", "question": "house_vote"}]:
		_check(not _card().show_event(event, ""), "the player does not hear of it: " + event.type)
		_event(event)
		_show(sim)
		_check(not _card().visible and _text("StoryOnCard").is_empty(), "nothing shows: " + event.type)


func test_the_audit() -> void:
	var sim := _new_paused_run()
	_ask(sim, AUDIT)
	_check("60 metal" in _text("Stake"), "the audit names its stake")
	_check("falls 4 to 5" in _text("QuestionText"), "it names the falls")
	(_control("Stake") as Button).pressed.emit()
	_check(sim.command.answer == "stake", "the stake is sent")

	sim.state.questions.audit = RUNNING
	_end(sim, {"type": "question_answered", "question": "audit", "answer": "stake", "metal_paid": 60})
	_check(_card().visible and not _control("QuestionBody").visible, "a running audit is one line")
	(_control("QuestionFold") as Button).pressed.emit()
	_check(_control("QuestionBody").visible, "that opens to show the conditions")

	sim.state.questions.audit = null
	_end(sim, {"type": "audit_failed", "reason": "crew_down", "crew": 2, "shield": null})
	_check(sim.state.crews[1].name + " went down" in _text("QuestionText"), "a lost audit says why: " + _text("QuestionText"))
	for reason: String in ["pad_hurt", "shield_failed", "nobody_outside"]:
		_end(sim, {"type": "audit_failed", "reason": reason, "crew": null, "shield": null})
		_check(not "questions." in _text("QuestionText"), "there are words for " + reason)
	_event({"type": "phase_started", "phase": "warning", "fall": 5, "ends_at_step": 9})
	_show(sim)
	_check(not _card().visible, "a result makes way for the next warning")


func test_turning_down_says_so_and_can_be_closed() -> void:
	var sim := _new_paused_run()
	_ask(sim, AUDIT)
	(_control("Neither") as Button).pressed.emit()
	_check(sim.command == {"type": "answer_question", "question": "audit", "answer": "neither", "step": sim.steps},
			"the answer is sent: %s" % sim.command)
	_end(sim, {"type": "question_answered", "question": "audit", "answer": "neither", "metal_paid": 0})
	_check(_text("QuestionTitle") == "No audit", "the card says so: " + _text("QuestionTitle"))
	_check(not _control("Neither").visible, "there is nothing left to answer")
	(_control("QuestionFold") as Button).pressed.emit()
	_show(sim)
	_check(not _card().visible, "a result closes for good")


func test_an_unanswered_audit_leaves_the_map_clear() -> void:
	var sim := _new_paused_run()
	_ask(sim, AUDIT)
	# The simulation begins the warning first, and then says that time ran out.
	_event({"type": "phase_started", "phase": "warning", "fall": 4, "ends_at_step": 9})
	_end(sim, {"type": "question_lapsed", "question": "audit"})
	_check(not _card().visible, "nothing covers the map during the fall")


func test_continue_shows_what_is_still_open() -> void:
	var sim := _new_paused_run()
	sim.state.questions = {"open": null, "house_rule": null, "audit": RUNNING}
	_sim.save()
	_sim.continue_run()
	_check(_card().visible and _text("QuestionTitle") == "Audit: keep one crew outside", "a running audit is back")


func test_the_story_speaks_on_the_card() -> void:
	var sim := _new_paused_run()
	_ask(sim, AUDIT)
	_event({"type": "question_asked", "question": "audit", "ends_at_step": 9})
	_check(_control("StoryOnCard").is_visible_in_tree(), "Tally speaks")
	_check(_text("StoryOnCard").split("\n").size() == 2, "the bet, and its rule: " + _text("StoryOnCard"))
	for reason: String in ["crew_down", "pad_hurt", "shield_failed", "nobody_outside"]:
		_event({"type": "phase_started", "phase": "warning", "fall": 5, "ends_at_step": 9})
		_check(_text("StoryOnCard").is_empty(), "the warning clears what was said")
		_end(sim, {"type": "audit_failed", "reason": reason, "crew": 2 if reason == "crew_down" else null, "shield": null})
		_check(_control("StoryOnCard").is_visible_in_tree() and not "{" in _text("StoryOnCard"),
				"there is a line for %s: %s" % [reason, _text("StoryOnCard")])


func test_keys_reach_the_answers() -> void:
	var sim := _new_paused_run()
	await _press_key(KEY_Y)
	_check(not _control("Notice").is_visible_in_tree() or not "no question" in _text("Notice"), "the key is silent while questions are off")
	_ask(sim, {})
	await _press_key(KEY_Y)
	_check("no question" in _text("Notice"), "the key says when there is nothing to answer")
	for size: Vector2i in [Vector2i(1280, 720), Vector2i(400, 860)]:
		tree.root.size = size
		for keys: Array in [[[KEY_DOWN], "neither"], [[KEY_DOWN, KEY_UP], "stake"]]:
			sim.command = {}
			_ask(sim, {})
			_ask(sim, AUDIT)
			await _settle()
			await _press_key(KEY_Y)
			for key: Key in keys[0]:
				await _press_key(key)
			await _press_key(KEY_ENTER)
			_check(sim.command.get("answer") == keys[1], "arrows and Enter answer at %s: %s" % [size, sim.command])


func test_it_fits_on_phones() -> void:
	var sim := _new_paused_run()
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size in PHONES:
			tree.root.size = size
			_ask(sim, {})
			_ask(sim, AUDIT)
			_card().story.text = "An outside auditor would like to watch. Stake some metal, or decline.\nOne crew has to stay outside through each fall. I did not write the rule."
			_card().story.show()
			_card()._open(true)
			await _settle()
			var scroll := _control("TopScroll") as ScrollContainer
			for name: String in ["QuestionFold", "Stake", "Neither"]:
				var button := _control(name) as Button
				if not button.is_visible_in_tree():
					continue
				scroll.ensure_control_visible(button)
				await tree.process_frame
				var rect := button.get_global_rect()
				var room := scroll.get_global_rect().grow(1)
				var when := "%s at %s, %d%%" % [name, size, roundi(factor * 100)]
				_check(rect.size.x >= 48 and rect.size.y >= 48, "finger sized: " + when)
				_check(rect.position.x >= room.position.x and rect.end.x <= room.end.x, "not cut off: " + when)
				_check(room.encloses(rect) or rect.size.y > room.size.y and rect.intersection(room).size.y >= 48,
						"in reach: " + when)
	TextSize.apply(tree, 1.0)


func _card() -> QuestionCard:
	return hud.question


func _ask(sim: FakeSim, question: Dictionary) -> void:
	sim.state.questions = {"open": null if question.is_empty() else question, "house_rule": null, "audit": null}
	_show(sim)


## The question is over, as this event says.
func _end(sim: FakeSim, event: Dictionary) -> void:
	sim.state.questions.open = null
	_event(event)
	_show(sim)


func _show(sim: FakeSim) -> void:
	_sim.advanced.emit(sim.steps)


func _event(event: Dictionary) -> void:
	_sim.event_received.emit({"step": 1}.merged(event))


func _settle() -> void:
	for frame in FitScroll.SETTLE_FRAMES + 4:
		await tree.process_frame
