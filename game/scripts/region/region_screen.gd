class_name RegionScreen
extends Node3D
## The screen for one region. Connects the simulation, the map, the orders and the panels.

signal screen_wanted(id: StringName)
## The player wants the settings, which lie on top of this screen.
signal settings_wanted

const LEAVE := "res://scenes/menu/leave_screen.tscn"

@onready var _sim: SimLink = $SimLink
@onready var _orders: Orders = $Orders
@onready var _camera: MapCamera = $MapCamera
@onready var _ground: Ground = $Ground
@onready var _region: RegionView = $RegionView
@onready var _features: RegionFeatures = $Features
@onready var _hud: Hud = $Hud
@onready var _play_log: PlayLog = $PlayLog
@onready var _sound: GameSound = $GameSound
@onready var _places: PlaceSound = $PlaceSound
@onready var _story: StoryReader = $StoryReader

## Whether the simulation refused the last order. It answers at once.
var _was_refused := false
## Whether the last tap on the map gave an order.
var _tap_ordered := false
var _report := FallReport.new()
## What Restart asked, while it waits for the second press.
var _question := ""
var _crew_names := {}
var _run_over := false
var _step_shown := 0
## Whether the run goes on once nothing covers the screen.
var _resume := false
var _leave: LeaveScreen
var _lasting: LastingPage
## The crews that wait for treatment as calm begins, by name, and what it costs in rare metal.
var _awaiting: Dictionary[String, int] = {}
## The crews that the game already slowed down for in this fall, because they had to leave a zone.
var _slowed_for: Dictionary[int, bool] = {}
var _slowed_at := -1
## The names of those that have to leave, until the message about them shows.
var _leaving: Array[String] = []
## How many piles of metal slag has uncovered in this moment.
var _uncovered := 0


## Whether crews take shelter by themselves in this run. Null while that is not known.
var _shelter_alone: Variant = null
## Whether this run has said what the shelter does.
var _told_of_shelter := false
## What was said of the last order, if it was a repair without metal.
var _lacks_metal := ""


func _ready() -> void:
	_camera.bounds = Rect2(Vector2.ZERO, _ground.size_in_metres())
	_camera.look_at_ground(_ground.position)
	_camera.ground_tapped.connect(_on_ground_tapped)
	_camera.let_go.connect(_orders.clear)
	_hud.setup.length_of = _sim.run_length
	_hud.setup.start_pressed.connect(_on_start_pressed)
	_hud.setup.continue_pressed.connect(continue_saved_run)
	_hud.setup.check_pressed.connect(_on_check_pressed)
	_hud.setup.restart_asked.connect(_on_restart_asked)
	_hud.setup.restart_dropped.connect(_on_restart_dropped)
	_hud.setup.copy_log_pressed.connect(_on_copy_log_pressed)
	_hud.setup.settings_pressed.connect(settings_wanted.emit)
	_hud.setup.menu_pressed.connect(_on_menu_pressed)
	_hud.report.play_again_pressed.connect(_on_play_again_pressed)
	_hud.report.upgrades_pressed.connect(func() -> void: _open_lasting(_hud.setup.seed_value()))
	_hud.pause_pressed.connect(_on_pause_pressed)
	_hud.speed_pressed.connect(_sim.set_speed)
	_hud.cancel_pressed.connect(_orders.clear)
	_hud.status.stores_pressed.connect(_on_stores_pressed)
	_hud.setup_opened.connect(_orders.clear)
	_hud.orders.crew_pressed.connect(_on_crew_pressed)
	_hud.orders.add_crews_toggled.connect(func(on: bool) -> void: _orders.adding = on)
	_hud.orders.all_crews_pressed.connect(_orders.choose_all_crews)
	_hud.orders.shelter_pressed.connect(_orders.shelter)
	_hud.orders.gather_pressed.connect(_orders.gather)
	_hud.orders.treat_pressed.connect(_orders.treat)
	_hud.orders.repair_pad_pressed.connect(_orders.repair_pad)
	_hud.orders.repair_shield_pressed.connect(_orders.repair_shield)
	_hud.orders.build_shield_pressed.connect(_orders.toggle_new_shield)
	_hud.question.answered.connect(_on_question_answered)
	_hud.targets.picked.connect(_on_target_picked)
	_hud.targets.place_moved.connect(func(x: int, y: int) -> void: _ground.mark(Ground.tile_at(Ground.to_world(x, y))))
	_hud.targets.closed.connect(_ground.unmark)
	_hud.notice.message_shown.connect(_hud.targets.show_message)
	_hud.hint.hint_shown.connect(_hud.targets.show_message)
	_orders.command_given.connect(_on_command_given)
	_orders.choice_changed.connect(_on_choice_changed)
	_orders.notice_wanted.connect(_say)
	_hud.orders.refused.connect(_say)
	_orders.notice_outdated.connect(_hud.notice.take_back)
	_orders.map_needed.connect(_hud.notice.hide)
	for feature in RegionFeatures.ALL:
		add_feature(feature.new())
	_hud.orders.menu.gather(_features.offers())
	_orders.feature_things = _features.things
	_orders.crew_at_badge = _region.crew_at_badge
	_orders.at_outpost = _features.at_outpost
	_orders.unit_at_badge = _features.unit_at_badge
	_hud.targets.feature_things = _features.things
	_hud.targets.feature_words = _features.words_at
	_hud.targets.crew_words = _features.words_for_crew
	_region.feature_labels = _features.labels
	_region.feature_width = _features.width_at
	_region.feature_things = _features.standing
	_region.feature_crowds = _features.crowds
	_region.named_zones = _features.named_zones
	_region.ways_in = _features.ways_in
	_region.is_paused = func() -> bool: return _sim.paused
	_play_log.watch(_sim, _camera)
	_story.opening = _hud.status.story_opening
	_story.above_report = _hud.report.story_above
	_story.below_report = _hud.report.story_below
	_story.reply = _hud.story_reply
	_story.on_card = _hud.question.story
	_story.crew_node = _region.crew_body
	_story.watch(_sim)
	_sim.pace_changed.connect(_on_pace_changed)
	_sim.started.connect(_on_started)
	_sim.advanced.connect(_on_advanced)
	_sim.frame_passed.connect(_features.draw)
	_sim.frame_passed.connect(_region.draw)
	_region.covered = _hud.covers
	_region.safe_part = _hud.safe_part
	_region.pointers = _hud.pointers
	_hud.pointers.pressed.connect(_camera.look_at_ground)
	_sim.event_received.connect(_on_event)
	($Hints as Hints).watch(_sim, _orders, _hud)
	_sim.save_failed.connect(func() -> void: _hud.notice.show_notice(tr("screen.save.failed")))
	_hud.show_pace(false, true, _sim.speed)
	look_for_save()
	_sound.play_menu()
	# With a menu, Android's back button goes there instead of closing the game.
	get_tree().quit_on_go_back = not Main.with_menu


func _exit_tree() -> void:
	get_tree().quit_on_go_back = true


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_GO_BACK_REQUEST and Main.with_menu and _hud.visible:
		_on_menu_pressed.call_deferred()


func add_feature(feature: RegionFeature) -> void:
	feature.orders = _orders
	feature.sim = _sim
	feature.camera = _camera
	feature.order_given.connect(_on_command_given)
	feature.notice_wanted.connect(_say)
	feature.news_wanted.connect(func(words: String) -> void: _add_news.call_deferred(words))
	_features.add_child(feature)
	for button in feature.buttons():
		if feature is StagesFeature or feature is FinishFeature:
			_hud.add_run_order(button)
		else:
			_hud.orders.add_button(button)
	if feature is RigsFeature:
		_hud.orders.hold_rigs((feature as RigsFeature).row)
	var top := feature.top_panel()
	if top != null:
		_hud.add_top_panel(top)
	var order := feature.order_panel()
	if order != null:
		_hud.orders.add_panel(order)


## Stops the run and every control while something lies on top, such as the settings.
func cover(on: bool) -> void:
	_hud.visible = not on
	for part: Node in [_hud, _camera]:
		part.process_mode = Node.PROCESS_MODE_DISABLED if on else Node.PROCESS_MODE_INHERIT
	if on:
		_resume = not _sim.paused
	if _resume:
		_sim.set_paused(on)
	# The settings may have changed the colours or the movement.
	if not on and _sim.is_running():
		_show_snapshot()
		_tell_settings()


## Tells the simulation what the player chose, if that is news to this run.
func _tell_settings() -> void:
	var alone := CrewSection.shelter_alone()
	if alone != _shelter_alone and not _run_over:
		_shelter_alone = alone
		_sim.tell({"type": "set_shelter_alone", "on": alone})


## Offers to go on with the saved run, or says why that is not possible.
func look_for_save() -> void:
	var problem := _sim.check_save()
	_hud.setup.offer_continue(problem.is_empty())
	if not _sim.is_running():
		# This line stays, unlike a notice, so that nobody is left wondering where their run went.
		_hud.status.show_status(tr({"": "screen.start.or_continue", "no_save": "screen.start.begin"}
				.get(problem, "screen.save." + problem)))


## Goes on with the saved run. The setup panel uses it, and any screen that offers the same.
func continue_saved_run() -> void:
	if not _sim.continue_run().is_empty():
		# The file changed since it was checked. This says what is wrong with it now.
		look_for_save()


## Lets Main draw fewer frames while the run is paused, over, or not started.
func is_still() -> bool:
	return _sim.paused


## Goes to the menu, where Continue goes on with a saved run. Asks first when the run cannot be saved.
func _on_menu_pressed() -> void:
	if not _sim.is_running() or _run_over or _sim.save():
		screen_wanted.emit(&"menu")
		return
	cover(true)
	_leave = (load(LEAVE) as PackedScene).instantiate()
	_leave.closed.connect(_stay, CONNECT_DEFERRED)
	_leave.left.connect(screen_wanted.emit.bind(&"menu"))
	add_child(_leave)


func _stay() -> void:
	if _leave != null:
		_leave.free()
		_leave = null
		cover(false)


func _on_start_pressed(run_seed: int) -> void:
	if TallyProgress.is_on():
		_sim.give_up()
		if TallyProgress.has_pick():
			_open_lasting(run_seed)
			return
	_start(run_seed)


## The page about Tally's lasting upgrades, and then the run on this map.
func _open_lasting(run_seed: int) -> void:
	if _lasting != null:
		return
	cover(true)
	_lasting = LastingPage.open_on(self, true)
	_lasting.closed.connect(_close_lasting.bind(true), CONNECT_DEFERRED)
	_lasting.start_pressed.connect(func() -> void:
		_close_lasting(false)
		_start(run_seed), CONNECT_DEFERRED)


func _close_lasting(went_back: bool) -> void:
	if _lasting == null:
		return
	_lasting.free()
	_lasting = null
	cover(false)
	if not went_back:
		return
	if not _run_over:
		# The run was given up, so there is nothing here to go back to.
		screen_wanted.emit(&"menu")
		return
	_show_lasting_buttons()
	if TallyProgress.has_pick():
		_hud.notice.show_notice(tr("lasting.later.about"))


## What the report at the end of a run offers.
func _show_lasting_buttons() -> void:
	_hud.report.offer_upgrades(TallyProgress.has_pick(), TallyProgress.has_any())


func _start(run_seed: int) -> void:
	var problem := _sim.start(run_seed)
	if not problem.is_empty():
		_hud.notice.show_notice(problem)


func _on_restart_asked() -> void:
	_question = tr("screen.setup.end_run_notice" if _sim.is_running() else "screen.save.start_replaces")
	_hud.notice.show_notice(_question)


func _on_restart_dropped() -> void:
	if not _question.is_empty():
		_hud.notice.take_back(_question)
		_question = ""


func _on_play_again_pressed() -> void:
	_play_log.note_play_again()
	_hud.setup.press_start()


func _on_started(run_seed: int) -> void:
	_run_over = false
	_hud.setup.offer_continue(false)
	_awaiting.clear()
	_slowed_for.clear()
	_slowed_at = -1
	_hud.setup.ends_run = true
	_report.start_run()
	_ground.unmark()
	_ground.resize(_sim.snapshot().map_size)
	_camera.bounds = Rect2(Vector2.ZERO, _ground.size_in_metres())
	var pad: Dictionary = _sim.snapshot().pad
	if Looks.land:
		_ground.show_land(RegionLand.new(_sim.region(), Vector2i(pad.x, pad.y)))
	_camera.go_to(Ground.to_world(pad.x, pad.y))
	_region.clear()
	if Looks.land and Looks.models:
		_region.light(_ground, $Sun)
	_features.clear()
	_sound.clear()
	_places.clear()
	_places.set_paused(_sim.paused)
	_orders.clear()
	_hud.show_new_run()
	if _sim.was_continued:
		_region.show_craters(_sim.craters.craters)
		var now := _sim.snapshot()
		_report.continue_run(now.fall, now.phase, now.has("waves"))
		_hud.setup.show_seed(run_seed)
	# A run starts with this on. A saved one may have either.
	_shelter_alone = null if _sim.was_continued else true
	_tell_settings()
	_told_of_shelter = false
	_hud.notice.show_notice(tr("screen.start.give_order" if _sim.waits_for_order else "screen.save.continued"))


func _on_check_pressed() -> void:
	var result := _sim.platform_check()
	if result.is_empty():
		_hud.notice.show_notice(tr(SimLink.NO_SIM))
		return
	_sim.set_paused(true)
	_hud.status.show_status(tr("screen.check.result").format({"checksum": result}))


func _on_copy_log_pressed() -> void:
	var text := _play_log.text()
	if text.is_empty():
		_hud.notice.show_notice(tr("screen.play_log.none"))
	elif DisplayServer.has_feature(DisplayServer.FEATURE_CLIPBOARD):
		DisplayServer.clipboard_set(text)
		_hud.notice.show_notice(tr("screen.play_log.copied"))
	else:
		_hud.notice.show_notice(tr("screen.play_log.folder").format({"folder": ProjectSettings.globalize_path(_play_log.folder)}))


func _on_pause_pressed() -> void:
	if _run_over:
		_hud.notice.show_notice(tr("screen.pause.over"))
	elif _sim.is_running():
		_sim.set_paused(not _sim.paused)
	else:
		_hud.notice.show_notice(tr("screen.pause.nothing_runs"))


func _on_pace_changed(paused: bool, speed: int) -> void:
	_hud.show_pace(_sim.is_running(), paused, speed, _sim.waits_for_order)
	if _run_over:
		_hud.notice.hold(false)
	_places.set_paused(paused)
	if _sim.is_running():
		_show_step(_sim.step())


func _on_advanced(step: int) -> void:
	_show_step(step)
	_show_snapshot()


func _show_step(step: int) -> void:
	if _sim.waits_for_order:
		_hud.status.show_status(tr("screen.start.give_order"))
		return
	# This is for comparing devices. It tells a player nothing, so it moves on once a second.
	if not _sim.paused and absi(step - _step_shown) < _sim.steps_per_second():
		return
	_step_shown = step
	_hud.status.show_status(tr("screen.step.paused" if _sim.paused else "screen.step.running").format(
			{"step": step, "checksum": _sim.checksum()}), true)


func _show_snapshot() -> void:
	var snapshot := _sim.snapshot()
	for crew: Dictionary in snapshot.crews:
		_crew_names[crew.id] = crew.name
	_orders.steps_per_second = _sim.steps_per_second()
	_region.show_snapshot(snapshot, _sim.steps_per_second())
	_features.show_snapshot(snapshot, _sim.steps_per_second())
	_hud.orders.menu.gather(_features.offers())
	_orders.allows_several = snapshot.has("hiring")
	# After the features, because it asks them what there is to choose.
	_orders.update(snapshot)
	_sound.follow(snapshot)
	_places.follow(snapshot)
	var notes := _features.crew_notes()
	_region.show_crew_notes(notes)
	var charged: Array = snapshot.get("charges", {}).get("crews", [])
	_region.show_charges(charged)
	_hud.orders.charged = charged
	_hud.orders.crew_notes = notes
	_hud.orders.crews_to_move = _features.crews_to_move()
	_orders.crews_to_move = _hud.orders.crews_to_move
	_hud.orders.short_notes = _features.short_notes()
	_hud.show_snapshot(snapshot, _sim.steps_per_second())
	_on_choice_changed()


func _on_choice_changed() -> void:
	_features.show_choice(_orders)
	_region.choose(_orders.chosen_crews(), _orders.chosen_shield())
	_region.show_reach(_orders.chosen_shield(), _orders.choice == Orders.Choice.NEW_SHIELD)
	_hud.targets.show_choice(_orders.chosen_crews(), _orders.chosen_shield())
	_hud.orders.show_choice(_orders.chosen_crew(), _orders.chosen_crew_is_down(),
			_orders.chosen_crew_can_be_treated(), _orders.chosen_shield(), _orders.choice == Orders.Choice.NEW_SHIELD,
			_orders.choice in [Orders.Choice.PLACE, Orders.Choice.THING])
	_hud.orders.show_several(_orders.chosen_crews(), _orders.allows_several, _orders.adding)


func _on_event(event: Dictionary) -> void:
	if event.type in QuestionCard.EVENTS and not _hud.question.show_event(event, _crew_name(event.get("crew") if event.get("crew") != null else 0)):
		return
	_region.show_event(event)
	_features.show_event(event)
	_sound.play_event(event)
	_report.add(event, _crew_names)
	match event.type:
		"order_refused":
			_was_refused = true
			_say(_refusal(event.reason))
		"crew_awaits_treatment":
			_awaiting[_crew_name(event.crew)] = event.rare_metal_cost
			_hud.notice.show_notice(_who_awaits_treatment())
		"crew_finished":
			# What became of a nest is the news then, and its own message says it.
			# A repair without metal was told of when it was ordered, with what it needs.
			if event.reason not in ["work_done", "site_ended"] \
					and not (event.reason == "no_metal" and _hud.notice.is_showing(_lacks_metal)):
				_hud.notice.show_notice(tr("screen.crew.finished." + event.reason).format({"crew": _crew_name(event.crew)}))
		"fall_announced":
			if event.kind != "ordinary":
				_hud.notice.show_notice(FallForecast.words(_sim.snapshot()))
		"slag_landed":
			if event.size >= FallForecast.HUGE and FallForecast.huge_one_is_down(_sim.snapshot()):
				_hud.notice.show_notice(tr("screen.forecast.hidden_is_down"))
		"wave_started":
			# One that walks through a fall comes with its warning, which does the same.
			if event.timing == "in_calm":
				_slow_down()
				if AccessOptions.pause_at_warning:
					_sim.set_paused(true)
		"metal_uncovered":
			# Others come in the same moment, and one message counts them all.
			if _uncovered == 0:
				_say_what_is_new.call_deferred()
			_uncovered += 1
		"crew_in_zone":
			_on_crew_in_zone(event)
		"phase_started":
			_on_phase_started(event)
		"run_ended":
			_on_run_ended(event)


## Crews that were brought home may cost less than the others.
func _who_awaits_treatment() -> String:
	var prices := _awaiting.values()
	if prices.min() == prices.max():
		return tr_n("screen.crew.awaits_treatment", "screen.crew.await_treatment", _awaiting.size()).format(
				{"crews": tr("screen.list.names").join(_awaiting.keys()), "rare": prices[0]})
	var crews := _awaiting.keys().map(func(crew: String) -> String:
		return tr("screen.crew.with_price").format({"crew": crew, "rare": _awaiting[crew]}))
	return tr("screen.crew.await_at_prices").format({"crews": tr("screen.list.names").join(crews)})


## Gives the player time to see a danger that begins now. Says whether that changed the speed.
func _slow_down() -> bool:
	if not AccessOptions.slow_at_warning or _sim.speed == 1:
		return false
	_play_log.note_slowed()
	_sim.set_speed(1)
	return true


## Slows down once for each crew in a fall. A player who speeds up again knows about that crew, and
## about the others that had to leave at the same moment.
func _on_crew_in_zone(event: Dictionary) -> void:
	if event.crew not in _slowed_for and _slow_down():
		_slowed_at = event.step
	if event.step == _slowed_at:
		_slowed_for[event.crew] = true
	if not AccessOptions.pause_to_leave:
		return
	_sim.set_paused(true)
	# Others may have to leave at the same moment, and one message names them all.
	if _leaving.is_empty():
		_say_who_leaves.call_deferred()
	var crew := _crew_name(event.crew)
	if crew not in _leaving:
		_leaving.append(crew)


func _say_who_leaves() -> void:
	_hud.notice.show_notice(tr_n("accessibility.paused.leave", "accessibility.paused.leave.many", _leaving.size()).format(
			{"crews": Orders.names_of(_leaving)}))
	_leaving.clear()


func _say_what_is_new() -> void:
	_hud.notice.show_notice(tr_n("screen.pile.uncovered", "screen.pile.uncovered.many", _uncovered).format({"count": _uncovered}))
	_uncovered = 0


## Later, so that it joins what the same step says about the coming fall.
func _warn_of_heavy_falls() -> void:
	var words := CalmLength.heavy_falls(_sim.snapshot())
	if not words.is_empty():
		_hud.notice.add_news(words)


func _on_phase_started(event: Dictionary) -> void:
	match event.phase:
		"calm":
			_awaiting.clear()
			_warn_of_heavy_falls.call_deferred()
		"warning":
			_slowed_for.clear()
			_report.start_fall(event.fall)
			_hud.report.hide()
			_slow_down()
			_hud.question.forget_result()
			if AccessOptions.pause_at_warning:
				_sim.set_paused(true)
				_hud.notice.show_notice(tr("accessibility.paused.areas" if RoughFeature.hides_places(_sim.snapshot()) else "accessibility.paused.warning"))
			else:
				_hud.notice.show_notice(tr("rough.warning" if RoughFeature.hides_places(_sim.snapshot()) else "screen.warning"))
		"salvage":
			var others := _features.losses()
			var title := _report.title(others)
			_hud.report.show_report(title, _features.add_to_report(_report.text(others), false), false)
			_hud.targets.show_message(title)
			_report.end_fall()
			if AccessOptions.pause_at_report:
				_sim.set_paused(true)
				_hud.notice.show_notice(tr("accessibility.paused.report"))
			else:
				await _open_beside_pad()
				# On a phone the report often starts as its title, which leaves this out.
				if event.fall == 1 and _hud.report.visible and not _hud.report.is_open():
					_hud.notice.show_notice(tr("screen.rare_metal"))


func _on_run_ended(event: Dictionary) -> void:
	_run_over = true
	QuestionCard.note_run_end()
	_hud.setup.ends_run = false
	_hud.notice.hide()
	_orders.clear()
	_sim.set_paused(true)
	var title := tr(_features.end_title(event.outcome)).format({"fall": event.fall})
	var score := tr("screen.report.score").format(
			{"kept": event.rare_metal, "gathered": event.rare_metal_gathered})
	_show_lasting_buttons()
	_hud.report.show_report(title, _features.add_to_report(score + "\n" + _report.run_text(), true), true)
	_hud.targets.close()


func _on_ground_tapped(point: Vector3) -> void:
	if not _ground.has_point(point):
		_hud.notice.show_notice(_refusal("outside_map"))
		return
	_tap_ordered = false
	var did_something := _orders.tap(point, _camera.unproject_position)
	# A shield often stands on the outpost, so choosing one and letting it go counts too.
	var is_idle := not _tap_ordered and _orders.choice in [Orders.Choice.NOTHING, Orders.Choice.SHIELD]
	var answer := _story.answer_tap(Ground.to_units(point)) if is_idle and _sim.is_running() else ""
	if not did_something:
		_ground.mark(Ground.tile_at(point))
	if not answer.is_empty():
		_orders.clear()
		_hud.notice.show_notice(answer)
	# A press that puts a message away does not bring the next one.
	elif not did_something and _sim.is_running() and not _hud.notice.was_pressed:
		_hud.notice.show_notice(tr("screen.crew.choose_then_tap"))


func _on_target_picked(target: Dictionary) -> void:
	if not _orders.pick(target):
		_hud.notice.show_notice(tr("accessibility.list.choose_first"))


func _on_command_given(command: Dictionary) -> void:
	_tap_ordered = true
	_hud.notice.hide()
	_ground.unmark()
	var told := PackedStringArray()
	if _orders.is_for_one(command):
		told.append(tr("screen.crew.only_one").format({"crew": _crew_name(command.crew)}))
		_hud.notice.show_notice(told[0])
	# A copy of each crew, because the snapshot may be the simulation's own.
	var crews: Array = _sim.snapshot().crews.duplicate(true) if command.has("crew") else []
	var was_covered: bool = command.type == "move_shield" and ShieldReach.covers_pad(_sim.snapshot())
	var refused: Array[int] = []
	var orders := _orders.for_each_crew(command)
	for one in orders:
		_was_refused = false
		_sim.send(one)
		if _was_refused and one.has("crew"):
			refused.append(one.crew)
	if was_covered and not ShieldReach.covers_pad(_sim.snapshot()):
		_hud.notice.show_notice(tr("screen.shield.leaves_outpost"))
	if command.has("crew"):
		_orders.end_order(command, refused)
		var left := LeftWork.words(crews, _sim.snapshot().crews)
		_lacks_metal = RepairMetal.words(command, _sim.snapshot()) if refused.size() < orders.size() else ""
		for words: String in [left, _lacks_metal]:
			if not words.is_empty():
				told.append(words)
				_hud.notice.show_notice(" ".join(told))
		if told.is_empty() and refused.is_empty() and not _orders.words_if_taken.is_empty():
			_hud.notice.show_notice(_orders.words_if_taken)
		elif told.is_empty():
			_tell_of_shelter(ShelterWords.sent_in(crews, _sim.snapshot().crews))
	# Shows the result even while paused.
	_show_snapshot()
	_uncover_pad()


## Once in each run, and again for crews that are hurt, because those have most to gain from it.
func _tell_of_shelter(crews: Array) -> void:
	var hurt := crews.filter(func(crew: Dictionary) -> bool: return crew.health < crew.max_health)
	if not hurt.is_empty() or not (_told_of_shelter or crews.is_empty()):
		_told_of_shelter = true
		_hud.notice.show_notice(ShelterWords.for_crews(crews if hurt.is_empty() else hurt))


## A new report that would cover the pad starts as its title. Its place is known only once it
## has been laid out, so it stays unseen until then.
func _open_beside_pad() -> void:
	_hud.report.modulate.a = 0.0
	for frame in 2:
		await get_tree().process_frame
	_uncover_pad()
	_hud.report.modulate.a = 1.0


## An order means that the player has read enough. A report over the pad then shrinks to its
## title, and its button shows the rest again.
func _uncover_pad() -> void:
	if not _hud.report.visible or _hud.report.is_run_over():
		return
	var pad: Dictionary = _sim.snapshot().pad
	var middle := Ground.to_world(pad.x, pad.y)
	var radius: float = pad.radius / Ground.UNITS_PER_METRE
	var seen := Rect2(_camera.unproject_position(middle), Vector2.ZERO)
	for side: Vector3 in [Vector3.LEFT, Vector3.RIGHT, Vector3.FORWARD, Vector3.BACK]:
		seen = seen.expand(_camera.unproject_position(middle + side * radius))
	if _hud.report.get_global_rect().intersects(seen):
		_hud.report.open(false)


func _on_question_answered(question: String, answer: String) -> void:
	_on_command_given({"type": "answer_question", "question": question, "answer": answer})


func _crew_name(id: int) -> String:
	return _crew_names.get(id, tr("screen.crew.unknown"))


## Shows a message. A player who lacks metal also reads which crews could fetch some.
func _say(words: String) -> void:
	if words == tr("screen.refused.not_enough_metal") and _sim.is_running():
		words = " ".join([words, IdleCrews.advice(_sim.snapshot())]).strip_edges()
	_hud.notice.show_notice(words)


## At the end of a run, its report says all that still matters.
func _add_news(words: String) -> void:
	if not _run_over:
		_hud.notice.add_news(words)


## Shows everything that is stored, or without goods only what the rare metal is for.
func _on_stores_pressed() -> void:
	for feature: Node in _features.get_children():
		if feature is StoresFeature and (feature as StoresFeature).toggle():
			_hud.reveal_at_top((feature as StoresFeature).top_panel())
			return
	_hud.notice.show_notice(tr("screen.rare_metal"))


## Chooses a crew or lets it go. One that waits for work out of sight comes into view.
func _on_crew_pressed(id: int) -> void:
	_orders.toggle_crew(id)
	var snapshot := _sim.snapshot()
	for crew: Dictionary in snapshot.crews:
		if crew.id == id and _orders.chosen_crew() == id and IdleCrews.is_idle(crew, snapshot):
			var at := Ground.to_world(crew.x, crew.y)
			if not _hud.map_part().has_point(_camera.unproject_position(at)):
				_camera.look_at_ground(at)


## Says why the simulation refused an order. It may give reasons this does not know.
func _refusal(reason: String) -> String:
	var key := "screen.refused." + reason
	var text := tr(key)
	if text == key:
		text = tr("screen.refused.other")
	var why := _orders.why_refused(reason)
	return text if why.is_empty() else why


## Called by the screen switcher, when another screen says how this one should begin.
func open_with(details: Dictionary) -> void:
	if details.get("continue", false):
		continue_saved_run()
	elif details.get("new", false):
		if details.has("seed"):
			_hud.setup.start_new(details.seed)
		else:
			_hud.setup.start_new()
