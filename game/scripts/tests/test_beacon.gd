extends "screen_test.gd"
## Placing, moving and reading the slag beacon, by every way to play.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360), Vector2i(890, 400)]
## Beside two landing zones, a free place near nothing, and one that would hurt the pad.
const GOOD := Vector2i(11136, 7040)
const EMPTY := Vector2i(12288, 9472)
const BAD := Vector2i(9500, 7400)
const ZONES: Array[Vector2i] = [Vector2i(11900, 7040), Vector2i(10600, 6400)]


class BeaconSim:
	extends FakeSim

	var reach := 1500
	## Whether slag near `EMPTY` may be in reach.
	var maybe := false

	func _init() -> void:
		state["beacon"] = {"metal_cost": 40, "reach": 1500, "hold": 5, "standing": null}

	func warn() -> void:
		state.phase = "warning"
		state.zones = []
		for index in 2:
			state.zones.append({"zone": index + 1, "x": ZONES[index].x, "y": ZONES[index].y, "radius": 768,
					"blast_radius": 1024, "likely_size": 2})

	func _call_at(x: int, y: int) -> Dictionary:
		var takes := []
		if state.phase != "calm" and Vector2i(x, y).distance_to(EMPTY) > 1000:
			takes = [1, 2]
		var some := not takes.is_empty()
		if maybe and not some:
			return {"x": x, "y": y, "reach": reach, "takes": [], "may_take": [1], "may_take_percent": 60, "size": 0, "blast_radius": 0,
					"largest_size": 3, "largest_blast_radius": 1536, "would_hurt_pad": false}
		var more := {"may_take": [3], "may_take_percent": 90} if maybe else {}
		return {"x": x, "y": y, "reach": reach, "takes": takes, "size": 4 if some else 0, "blast_radius": 2048 if some else 0,
				"largest_size": 6 if some else 0, "largest_blast_radius": 3072 if some else 0,
				"would_hurt_pad": some and Vector2i(x, y).distance_to(BAD) < 600}.merged(more)

	func beacon_spot(x: int, y: int) -> Dictionary:
		var refused: Variant = null
		if state.phase not in ["calm", "warning"]:
			refused = "too_late"
		elif state.beacon.standing == null and state.metal < 40:
			refused = "not_enough_metal"
		return _call_at(x, y).merged({"metal": 40 if state.beacon.standing == null else 0, "refused": refused})

	func stand(x: int, y: int) -> void:
		# A new one, because the real simulation never changes a snapshot it has given.
		state.beacon = state.beacon.merged({"standing": _call_at(x, y)}, true)

	func send(sent: Dictionary) -> Array:
		if sent.type != "place_beacon":
			return super(sent)
		command = sent
		var paid := 40 if state.beacon.standing == null else 0
		stand(sent.x, sent.y)
		return [{"type": "beacon_placed", "step": steps, "x": sent.x, "y": sent.y, "metal_paid": paid}]


func test_hidden_while_the_feature_is_off() -> void:
	_new_paused_run()
	await tree.process_frame
	_check(not _control("Beacon").is_visible_in_tree(), "no button without a beacon")
	await _press_key(KEY_V)
	_check(orders.choice == Orders.Choice.NOTHING, "and its key does nothing")


func test_placing_by_touch() -> void:
	var sim := _new_beacon_run()
	await _frames()
	_check("40 metal" in _text("Beacon"), "the button says the price")
	await _tap_in_build("Beacon")
	await _frames()
	_check("23 metres" in _said() and "size 5" in _said(), "it says how far and how much: " + _said())
	_check((_control("PlaceBeacon") as Button).disabled, "nothing can be placed before a place is chosen")
	await _tap(_on_screen(EMPTY.x, EMPTY.y))
	await _frames()
	_check(_said() == tr("beacon.not_known_yet"), "in calm nobody knows what it will call")
	sim.warn()
	_sim.advanced.emit(sim.steps)
	await _frames()
	_check(_said() == "The nearest slag is 16 metres too far away.", "with the forecast, it says how far away slag is: " + _said())
	await _tap(_on_screen(GOOD.x, GOOD.y))
	await _frames()
	_check(sim.command.is_empty(), "one tap only shows it")
	_check("2 pieces" in _said() and "4" in _said() and "6" in _said(), "both sizes are named: " + _said())
	_check("4" in _feature()._preview.label.text and "6" in _feature()._preview.label.text, "on the map too")
	_check(_feature()._preview._trail.multimesh.instance_count > 4, "and dots lead to it from what it takes")
	_check(_zone_words() == [false, false], "the zones it takes leave the words to it")
	# A player who lines it up on something taps a little beside it.
	for step: Vector2 in [Vector2(2, 11), Vector2(2, 11), Vector2.ZERO]:
		_feature()._shown_at -= BeaconFeature.TOO_SOON
		await _tap(_on_screen(GOOD.x, GOOD.y) + step)
		await _frames()
		_check(sim.command.is_empty() and orders.placing == _feature(), "a second tap close by pays nothing: %s" % step)
		_check(_preview_on_screen().distance_to(_on_screen(GOOD.x, GOOD.y) + step) < 1.5, "and moves the marker there: %s" % step)
	await _tap(_centre("PlaceBeacon"))
	await _frames()
	_check(sim.command.get("type") == "place_beacon" and Vector2(sim.command.x, sim.command.y).distance_to(GOOD) < 40,
			"the button places it where it was last shown: %s" % sim.command)
	_check(orders.placing == null and _feature()._preview == null and _feature()._shape != null, "and it stands")
	_check(_text("Notice") == tr("beacon.placed"), "a message says that it works once")
	_check(_text("Beacon") == tr("beacon.move"), "now the button moves it")


func test_a_place_that_hurts_the_pad() -> void:
	var sim := _new_beacon_run()
	sim.warn()
	_sim.advanced.emit(sim.steps)
	await _tap_in_build("Beacon")
	await _frames()
	orders.pick({"kind": "place", "id": 0, "x": BAD.x, "y": BAD.y})
	await _frames()
	_check(_said().begins_with(tr("beacon.would_hurt_pad")), "it warns before anything is done: " + _said())
	_check(tr("beacon.map.hurts_pad") in _feature()._preview.label.text, "on the map too")
	_check(not (_control("PlaceBeacon") as Button).disabled, "but leaves the choice to the player")
	await _tap(_centre("PlaceBeacon"))
	await _frames()
	_check(tr("beacon.map.hurts_pad") in _feature()._shape.label.text, "and the map goes on warning")
	_check(_zone_words() == [false, false], "in words that the zones make room for")
	var words: MapLabel = _feature()._shape.label
	for other: MapLabel in _feature().labels() + [view._pad_label]:
		_check(other == words or not other._rect_on_screen(_camera).intersects(words._rect_on_screen(_camera)),
				"and that nothing covers: " + other.text)
	await _press_key(KEY_V)
	_check(_zone_words() == [false, false], "also while it is about to be moved")
	await _press_key(KEY_V)


func test_only_a_shield_protects_the_pad() -> void:
	var sim := _new_beacon_run()
	sim.warn()
	_sim.advanced.emit(sim.steps)
	await _tap_in_build("Beacon")
	orders.pick({"kind": "place", "id": 0, "x": GOOD.x, "y": GOOD.y})
	await _frames()
	_check(_said().begins_with(tr("beacon.only_shield")), "close to the pad, it says what the pad depends on: " + _said())
	orders.pick({"kind": "place", "id": 0, "x": 14000, "y": 13000})
	await _frames()
	_check(tr("beacon.only_shield") not in _said() and "2 pieces" in _said(), "further away it does not: " + _said())


func test_rough_areas() -> void:
	var now := {"phase": "warning", "pad": {"x": 2000, "y": 2000, "radius": 640}, "beacon": {"reach": 1500, "hold": 5},
			"zones": [{"x": 14000, "y": 9900, "radius": 900, "rough": true, "likely_size": 2}]}
	var maybe := {"x": 14000, "y": 8192, "reach": 1500, "takes": [], "may_take": [1], "may_take_percent": 51, "size": 0, "largest_size": 3,
			"largest_blast_radius": 1500, "would_hurt_pad": false}
	_check("Likely calls 1 piece of slag here, up to size 3" in BeaconWords.about(maybe, now), "a good chance: " + BeaconWords.about(maybe, now))
	_check("Likely calls about 2 pieces" in BeaconWords.about(maybe.merged({"may_take_percent": 160}, true), now), "a better one")
	var poor := maybe.merged({"may_take_percent": 49}, true)
	_check("Unlikely" in BeaconWords.about(poor, now) and BeaconWords.on_map(poor) == "Unlikely", "a poor one: " + BeaconWords.about(poor, now))
	_check(BeaconWords.on_map(maybe) == "Up to size 3", "on the map too: " + BeaconWords.on_map(maybe))
	_check(BeaconWords.about(maybe.merged({"would_hurt_pad": true}, true), now).begins_with(tr("beacon.would_hurt_pad")), "a danger comes first")
	var some := BeaconWords.about(maybe.merged({"takes": [2], "size": 2}, true), now)
	_check(some == "Calls 1 piece of slag for sure. Likely 1 more. Together up to size 3.", "what is sure comes first: " + some)
	_check(BeaconWords.why_nothing(maybe, now) == tr("beacon.just_missed"), "and when none came, it says why")
	maybe.erase("may_take")
	_check("about 4 metres" in BeaconWords.about(maybe, now), "one far off is about so far: " + BeaconWords.about(maybe, now))


func test_a_beacon_that_may_call_some() -> void:
	var sim := _new_beacon_run()
	sim.warn()
	sim.maybe = true
	sim.stand(EMPTY.x, EMPTY.y)
	_sim.advanced.emit(sim.steps)
	hud.notice.hide()
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 2, "ends_at_step": 9})
	await _frames()
	_check("Move the beacon" not in _text("Notice"), "no call to move it: " + _text("Notice"))
	_check(_feature()._shape.label.text == "Up to size 3" and _feature()._shape._blast_ring != null, "the map shows how much it can be")
	_check(_zone_words() == [true, true], "the areas keep their own words: %s" % [_zone_words()])
	_sim.event_received.emit({"type": "beacon_unanswered", "step": 1, "x": EMPTY.x, "y": EMPTY.y})
	_check("landed out of reach" in _text("Notice"), "if it called none, it says why: " + _text("Notice"))


func test_a_gale_can_carry_its_slag_to_the_pad() -> void:
	var pad := {"x": 8192, "y": 8192, "radius": 640}
	var spot := {"x": 14000, "y": 8192, "takes": [1], "size": 2, "largest_size": 3, "largest_blast_radius": 3072, "would_hurt_pad": false}
	var now := {"phase": "warning", "pad": pad, "zones": [], "beacon": {"reach": 1500, "hold": 3}}
	var only_shield := tr("beacon.only_shield")
	_check(only_shield not in BeaconWords.about(spot, now), "without wind it lands too far off")
	_check(only_shield in BeaconWords.about(spot.merged({"drifts_to": {"x": 11000, "y": 8192}}), now), "the wind can bring it close")
	_check(only_shield not in BeaconWords.about(spot.merged({"drifts_to": {"x": 15500, "y": 8192}}), now), "or carry it away")


func test_too_little_metal() -> void:
	var sim := _new_beacon_run()
	await _tap_in_build("Beacon")
	sim.state.metal = 5
	_sim.advanced.emit(sim.steps)
	await _tap(_on_screen(GOOD.x, GOOD.y))
	await _frames()
	_check(_said() == tr("screen.refused.not_enough_metal") and (_control("PlaceBeacon") as Button).disabled, "it says why not")
	_check(_feature()._preview._cross.visible, "and shows a cross")


func test_moving_by_mouse() -> void:
	var sim := _new_beacon_run()
	sim.warn()
	sim.stand(EMPTY.x, EMPTY.y)
	_sim.advanced.emit(sim.steps)
	await _click(_on_screen(EMPTY.x, EMPTY.y))
	_check(orders.placing == _feature(), "a click on the beacon picks it up")
	await _move_mouse(_on_screen(GOOD.x, GOOD.y))
	await _frames()
	_check("2 pieces" in _said() and _text("PlaceBeacon") == tr("beacon.move_here"), "the preview follows the mouse")
	_look_at_preview()
	await _click(_on_screen(GOOD.x, GOOD.y))
	_check(sim.command.get("type") == "place_beacon", "one click moves it")
	_check(_text("Notice") == tr("beacon.moved"), "and a message says so")


func test_a_click_that_needs_a_second_look() -> void:
	var sim := _new_beacon_run()
	sim.warn()
	_sim.advanced.emit(sim.steps)
	for case: Array in [[GOOD, false, "nobody saw the preview yet"], [EMPTY, true, "it would call nothing"]]:
		sim.command = {}
		orders.clear()
		_feature()._press_beacon()
		await _move_mouse(_on_screen(case[0].x, case[0].y))
		if case[1]:
			_look_at_preview()
		await _click(_on_screen(case[0].x, case[0].y))
		_check(sim.command.is_empty() and not _feature().spot.is_empty(), "the first click only marks the place, because " + case[2])
		var marked: Dictionary = _feature().spot
		await _move_mouse(_on_screen(GOOD.x + 1500, GOOD.y))
		_check(_feature().spot.x == marked.x and _feature().spot.y == marked.y, "the mouse can go to the button without moving it")
		_feature()._shown_at -= BeaconFeature.TOO_SOON
		await _click(_on_screen(case[0].x, case[0].y))
		_check(sim.command.get("type") == "place_beacon", "the second click puts it there: %s" % sim.command)


func test_placing_by_keys() -> void:
	var sim := _new_beacon_run()
	await _press_key(KEY_V)
	_check(orders.placing == _feature(), "the key starts")
	await _press_key(KEY_V)
	_check(orders.placing == null and not _control("BeaconPanel").visible, "and stops")
	await _press_key(KEY_V)
	_camera.go_to(Ground.to_world(GOOD.x, GOOD.y))
	await _press_key(KEY_ENTER)
	await _press_key(KEY_ENTER)
	_check(not _feature().spot.is_empty() and sim.command.is_empty(), "Enter marks the place under the cross")
	_feature()._shown_at -= BeaconFeature.TOO_SOON
	await _press_key(KEY_ENTER)
	_check(sim.command.get("type") == "place_beacon", "and places it there")
	await _press_key(KEY_V)
	await _press_key(KEY_ESCAPE)
	_check(orders.placing == null, "Escape stops")
	(screen.find_child("Cross", true, false) as Control).hide()


func test_the_list() -> void:
	var sim := _new_beacon_run()
	sim.warn()
	_sim.advanced.emit(sim.steps)
	await _tap_in_build("Beacon")
	hud.targets.open()
	await _frames()
	hud.targets._place = BAD
	_check(tr("beacon.would_hurt_pad") in hud.targets._open_ground().text, "the list says what it would do there")
	hud.targets._place = GOOD
	(_control("Place") as Button).pressed.emit()
	_feature()._shown_at -= BeaconFeature.TOO_SOON
	hud.targets._place = GOOD + Vector2i(TargetList.PLACE_STEP, 0)
	(_control("Place") as Button).pressed.emit()
	_check(sim.command.is_empty(), "one step further is another place")
	_feature()._shown_at -= BeaconFeature.TOO_SOON
	(_control("Place") as Button).pressed.emit()
	_check(sim.command.get("type") == "place_beacon", "the second press places it")
	hud.targets.close()
	var words: String = _feature().things(sim.snapshot())[0].text
	_check("2 pieces" in words and tr("beacon.stands") in words, "the list says what the beacon will do: " + words)


func test_a_fall() -> void:
	var sim := _new_beacon_run()
	sim.warn()
	sim.stand(GOOD.x, GOOD.y)
	_sim.advanced.emit(sim.steps)
	await _tap_in_build("Beacon")
	_check(orders.placing != null, "it can be moved until the fall begins")
	sim.state.phase = "fall"
	# By then the size is certain.
	sim.state.beacon.standing.merge({"size": 6, "blast_radius": 3072}, true)
	sim.state.zones = [{"zone": 1, "x": GOOD.x, "y": GOOD.y, "radius": 0, "blast_radius": 3072, "likely_size": 6}]
	_sim.event_received.emit({"type": "beacon_answered", "step": 1, "x": GOOD.x, "y": GOOD.y, "zone": 1, "zones": [1, 2],
			"size": 6, "blast_radius": 3072})
	_sim.advanced.emit(sim.steps)
	await _frames()
	_check(orders.placing == null and (_control("Beacon") as Button).disabled, "then no longer")
	_check(_zone_words() == [true], "the slag that comes down says its size again")
	_check("2 pieces" in _text("Notice") and "size 6" in _text("Notice"), "a message says what it called: " + _text("Notice"))
	var drawn: Node3D = screen.get_node("RegionView")._zones[1]
	_check(drawn.position.distance_to(Ground.to_world(GOOD.x, GOOD.y)) < 1.0, "the landing zone moves to the beacon")
	_check((drawn.get_child(0) as MapLabel).text == tr("screen.map.size.certain").format({"size": 6}), "and says its real size")
	_check(_feature()._shape._trail.multimesh.instance_count > 4, "the dots still show where from")
	var entries: Array = MapTargets.new().list(sim.snapshot(), 20).filter(func(one: Dictionary) -> bool: return one.kind == "zone")
	_check("size 6" in entries[0].text, "the list has words for so large a piece: " + entries[0].text)
	for type: String in ["shield_failed", "shield_took_blast", "pad_damaged", "crew_hurt"]:
		var report := FallReport.new()
		report.add({"type": type, "size": 6, "damage": 9, "health": 0, "cover": "none", "crew": 1}, {1: "Anvil"})
		_check("huge" in report.text() and "screen." not in report.text(), "the report has words for it: " + report.text())
	var moments := StoryMoments.new()
	moments.start_run(20)
	var harm: Dictionary = {"type": "pad_damaged", "zone": 1, "size": 6, "damage": 9, "health": 0, "cover": "none", "shield": null}
	moments.for_tally({"type": "zone_forecast", "zone": 1, "likely_size": 2}, "")
	moments.for_tally({"type": "beacon_answered", "zone": 1, "zones": [1, 2], "size": 6}, "")
	moments.for_tally(harm, "")
	_check(moments._claims[0].facts.forecast == "right", "nobody blames the forecast for what the player called")
	_check("2 pieces" in _feature().report(false), "and says what the beacon did")
	_check("2 pieces" in _feature().report(true), "also at the end of the run")
	_check(tr("beacon.stands") not in _feature().things(sim.snapshot())[0].text, "nobody is told to move it now")
	var before := _feature().report(false)
	_feature().clear()
	_feature().show_snapshot(sim.snapshot(), 20)
	_check(_feature().report(false) == before, "a run opened from a save in the fall still has the line")
	sim.state.beacon = sim.state.beacon.merged({"standing": null}, true)
	sim.state.zones = []
	_sim.advanced.emit(sim.steps)
	_check(_feature()._shape == null, "the beacon is gone once slag comes down on it")
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 2, "ends_at_step": 9})
	_check(_feature().report(false).is_empty(), "the next fall starts afresh")
	_sim.event_received.emit({"type": "beacon_unanswered", "step": 1, "x": 1, "y": 1})
	_check("called no slag" in _feature().report(false) and "{" not in _feature().report(false), "a beacon that called nothing is in the report")
	_new_paused_run()
	_check(_feature()._shape == null and not _control("Beacon").visible, "a run without a beacon starts clean")


func test_why_it_calls_nothing() -> void:
	var sim := _new_beacon_run()
	sim.state.beacon.hold = 3
	sim.stand(EMPTY.x, EMPTY.y)
	_sim.advanced.emit(sim.steps)
	sim.warn()
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 1, "ends_at_step": 9})
	sim.stand(EMPTY.x, EMPTY.y)
	_sim.advanced.emit(sim.steps)
	await _frames()
	_check(_text("Notice") == "Move the beacon: it reaches no slag here.", "the warning reminds to move it: " + _text("Notice"))
	_check("16 metres too far away" in _feature().things(sim.snapshot())[0].text, "the list says how far off it is")
	# The fall begins before its snapshot comes.
	_sim.event_received.emit({"type": "beacon_unanswered", "step": 9, "x": EMPTY.x, "y": EMPTY.y})
	_check(_text("Notice") == "The beacon called no slag. The nearest slag is 16 metres too far away. It stays for the next fall.",
			"a message says why: " + _text("Notice"))
	_check(_feature().report(false) == _text("Notice"), "and so does the report")
	sim.state.zones = [{"zone": 1, "x": EMPTY.x + 900, "y": EMPTY.y, "radius": 768, "blast_radius": 2048, "likely_size": 4}]
	_sim.advanced.emit(sim.steps)
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 2, "ends_at_step": 9})
	await _frames()
	_check(_text("Notice") == "Move the beacon: the slag near it is too large.", "or that it is too large: " + _text("Notice"))
	AccessOptions.pause_at_warning = true
	_check(BeaconWords.reminder(sim.state.beacon.standing, sim.state).begins_with("Paused. Move the beacon"),
			"it says why the game stands still, if it does")
	AccessOptions.pause_at_warning = false
	var close := {"x": EMPTY.x + 900 - 1500 - 60, "y": EMPTY.y, "reach": 1500}
	_check(BeaconWords.why_nothing(close, sim.state) == "The nearest slag is 1 metre too far away.", "one metre is one metre")
	await _press_key(KEY_V)
	orders.pick({"kind": "place", "id": 0, "x": EMPTY.x, "y": EMPTY.y})
	await _frames()
	_check(_said() == "The slag near here is size 4. The beacon holds 3.", "in words for a place too: " + _said())
	sim.state.zones[0].size_unknown = true
	_sim.advanced.emit(sim.steps)
	_check("size 4" not in _said() and "Nobody knows" in _said(), "dust hides the size: " + _said())
	sim.stand(GOOD.x, GOOD.y)
	_sim.advanced.emit(sim.steps)
	hud.notice.hide()
	_sim.event_received.emit({"type": "phase_started", "step": 1, "phase": "warning", "fall": 3, "ends_at_step": 9})
	await _frames()
	_check("Move the beacon" not in _text("Notice"), "nothing is said of one that calls some")


func test_a_nest_helps_only_from_close_by() -> void:
	var now := {"phase": "warning", "pad": {"x": 8192, "y": 8192, "radius": 640}, "beacon": {"reach": 1500, "hold": 3},
			"zones": [{"x": 11002, "y": 2656, "likely_size": 2}], "hive": {"nests": [{"x": 13440, "y": 3200, "health": 600}]}}
	var spot := {"x": 12929, "y": 3436, "reach": 1500, "takes": [], "size": 0, "largest_size": 0}
	_check(tr("beacon.nest_helps") in BeaconWords.about(spot, now), "it says to go closer")
	now.hive.nests[0].health = 0
	_check(tr("beacon.nest_helps") not in BeaconWords.about(spot, now), "not to one that is broken")
	now.hive.nests[0].health = 600
	_check(tr("beacon.nest_helps") not in BeaconWords.about(spot.merged({"reach": 3584}, true), now), "nor when it is close enough")


func test_rings_show_where_a_nest_helps() -> void:
	var sim := _new_beacon_run()
	var nests := [{"id": 1, "x": EMPTY.x, "y": EMPTY.y, "first": true, "health": 600, "max_health": 600, "eats_pile": null,
			"eats_at_step": null}, {"id": 2, "x": GOOD.x, "y": GOOD.y, "first": false, "health": 0, "max_health": 300,
			"eats_pile": null, "eats_at_step": null}]
	sim.state["hive"] = {"nests": nests, "pods": null, "watcher": null, "tactics": [], "hit_radius": 512,
			"beacon_within": 768, "crew_damage_per_second": 2, "crew_stops_at": 20}
	_sim.advanced.emit(sim.steps)
	await _frames()
	var rings := _feature()._nest_rings
	_check(rings.is_empty(), "no ring before a place is chosen")
	(_control("Beacon") as Button).pressed.emit()
	await _frames()
	_check(rings.keys() == [EMPTY], "a ring round the nest that is left, and none round a broken one")
	_check((rings[EMPTY] as LandMarking)._radius == 12.0, "it is as wide as the nest helps")
	sim.state.hive = sim.state.hive.merged({"nests": [nests[1]]}, true)
	_sim.advanced.emit(sim.steps)
	await _frames()
	_check(rings.is_empty(), "it goes with its nest")
	sim.state.hive = sim.state.hive.merged({"nests": nests}, true)
	_sim.advanced.emit(sim.steps)
	await _frames()
	_check(rings.size() == 1, "and comes back")
	orders.clear()
	await _frames()
	_check(rings.is_empty(), "no ring once the choice is over")


## The upgrade for every beacon, as the outpost sells it.
func _sell_magnet(sim: FakeSim) -> void:
	sim.state["upgrades"] = {"crew_speed_per_second": 384, "fitted": [], "parts": [{"upgrade": "magnet_beacon", "on": "beacon",
			"needs": null, "metal": 60, "rare_metal": 15, "reach": 2250, "hold": 5}]}


func test_the_magnet() -> void:
	var sim := _new_beacon_run()
	_sell_magnet(sim)
	sim.state.metal = 100
	sim.state.rare_metal = 20
	_sim.advanced.emit(sim.steps)
	await _tap_in_build("Beacon")
	await _frames()
	_check("23 metres" in _said() and not _control("FitMagnet").visible, "first it is about a place: " + _said())
	await _tap(_centre("Magnet"))
	await _frames()
	_check("35 metres away instead of 23" in _said(), "the button says what the upgrade does: " + _said())
	_check("60" in _text("FitMagnet") and "15" in _text("FitMagnet"), "and what it costs: " + _text("FitMagnet"))
	_check(sim.command.get("type") != "fit_upgrade" and not _control("PlaceBeacon").visible, "looking pays nothing")
	await _tap(_on_screen(GOOD.x, GOOD.y))
	await _frames()
	_check(_control("PlaceBeacon").visible and not _control("FitMagnet").visible, "a place leads back")
	_check(_feature()._preview.reach == 1500, "the ring has the reach of now")
	await _press_key(KEY_U)
	for case: Array in [["metal", 59, "screen.refused.not_enough_metal"], ["rare_metal", 14, "screen.refused.not_enough_rare_metal"],
			["phase", "warning", "upgrades.only_in_calm"]]:
		var was: Variant = sim.state[case[0]]
		sim.state[case[0]] = case[1]
		_sim.advanced.emit(sim.steps)
		_check(tr(case[2]) in _said() and (_control("FitMagnet") as Button).disabled, "it says why not: " + _said())
		sim.command = {}
		await _press_key(KEY_I)
		_check(sim.command.is_empty(), "and its key does nothing either")
		sim.state[case[0]] = was
	_sim.advanced.emit(sim.steps)
	await _tap(_centre("FitMagnet"))
	_check(sim.command.get("type") == "fit_upgrade" and sim.command.upgrade == "magnet_beacon" and sim.command.id == 0,
			"the button buys it at the outpost: %s" % sim.command)
	sim.state.upgrades = sim.state.upgrades.merged({"fitted": [{"on": "beacon", "id": 0, "upgrade": "magnet_beacon"}]}, true)
	sim.reach = 2250
	sim.state.beacon = sim.state.beacon.merged({"reach": 2250}, true)
	_sim.event_received.emit({"type": "upgrade_fitted", "step": 1, "upgrade": "magnet_beacon", "on": "beacon", "id": 0,
			"x": 0, "y": 0, "metal": 60, "rare_metal": 15, "ready_at_step": 1})
	_sim.advanced.emit(sim.steps)
	await _frames()
	_check("farther away" in _text("Notice") and "{" not in _text("Notice"), "a message says so: " + _text("Notice"))
	_check(not _control("Magnet").visible and _control("PlaceBeacon").visible, "it is sold only once")
	_check(_feature()._preview.reach == 2250, "the ring grows with it")
	hud.notice.hide()


## A mouse has its preview in sight, so one click pays. Not while the words are about the upgrade.
func test_a_click_leads_back_from_the_magnet() -> void:
	var sim := _new_beacon_run()
	_sell_magnet(sim)
	_sim.advanced.emit(sim.steps)
	await _tap_in_build("Beacon")
	sim.command = {}
	hud.notice.hide()
	await _press_key(KEY_U)
	_check("35 metres" in _said() and not _control("NoticePanel").visible, "the key shows the upgrade, and no other message")
	await _move_mouse(_on_screen(GOOD.x, GOOD.y))
	_look_at_preview()
	await _click(_on_screen(GOOD.x, GOOD.y))
	_check(sim.command.is_empty(), "the first click pays for nothing: %s" % sim.command)
	_check(_control("PlaceBeacon").visible and "23 metres" not in _said() and "35 metres" not in _said(), "it marks the place: " + _said())
	await _tap(_centre("PlaceBeacon"))
	_check(sim.command.get("type") == "place_beacon", "the button puts it there: %s" % sim.command)


func test_every_refusal_has_words() -> void:
	for key: String in ["screen.refused.too_late", "screen.refused.switched_off"]:
		_check(tr(key) != key, key + " has words")


## On phones, with a camera at an edge and round corners, everything can be read and pressed.
## Buildings are on as well, so that the row is as long as it gets.
func test_fits_phones() -> void:
	var sim := _new_beacon_run()
	sim.state["buildings"] = {"placed": [], "kinds": [{"kind": "powder_workshop", "width": 3, "depth": 2,
			"price": {"metal": 20, "rare_metal": 5}, "build_seconds": 10, "max_health": 100, "damage_per_size": 30}]}
	_sell_magnet(sim)
	# One that is not close enough to help, which adds a sentence.
	sim.state["hive"] = {"nests": [{"id": 1, "x": EMPTY.x + 900, "y": EMPTY.y, "first": true, "health": 600, "max_health": 600,
			"eats_pile": null, "eats_at_step": null}], "pods": null, "watcher": null, "tactics": [], "hit_radius": 512,
			"beacon_within": 768, "crew_damage_per_second": 2, "crew_stops_at": 20}
	sim.warn()
	_sim.advanced.emit(sim.steps)
	var area: SafeArea = hud.get_node("SafeArea")
	var was_clear := area.clear_part
	area.on_phone = true
	for factor: float in [1.0, 2.0]:
		TextSize.apply(tree, factor)
		for size in SIZES:
			var strip := Vector2i(0, 40) if size.y > size.x else Vector2i(40, 0)
			area.clear_part = func() -> Rect2i: return Rect2i(strip, size - strip)
			tree.root.size = size
			area._fit_screen()
			for at: Vector2i in [Vector2i.ZERO, BAD, EMPTY]:
				orders.clear()
				await _frames()
				(_control("Beacon") as Button).pressed.emit()
				# The longest words: some that it calls and more that it may call.
				sim.maybe = at == BAD
				if at != Vector2i.ZERO:
					orders.pick({"kind": "place", "id": 0, "x": at.x, "y": at.y})
				await _frames(14)
				await _check_fit("place %s at %s, %d%% text" % [at, size, factor * 100], factor == 1.0)
			_feature()._press_magnet()
			await _frames(14)
			await _check_fit("the magnet at %s, %d%% text" % [size, factor * 100], factor == 1.0)
	TextSize.apply(tree, 1.0)
	area.on_phone = false
	area.clear_part = was_clear
	area._fit_screen()
	tree.root.size = Vector2i(1280, 720)


func _check_fit(when: String, whole: bool) -> void:
	var panel := _control("BeaconPanel")
	var scroll := _control("OrderScroll") as ScrollContainer
	var safe := (hud.get_node("SafeArea/Rows") as Control).get_global_rect().grow(1)
	_check(panel.is_visible_in_tree(), "there is a panel: " + when)
	if whole:
		_check(_too_high() <= 0.0, "nothing scrolls: " + when)
	else:
		_check(scroll.get_global_rect().intersects(Rect2(panel.global_position, Vector2(48, 40))), "it opens in view: " + when)
	# The button that opened it is in the Build list, which closes, so that has no place to check.
	_check(not _control("Beacon").is_visible_in_tree(), "the Build list gives way: " + when)
	for part: Control in [panel.get_node("WordsPanel"), _control("PlaceBeacon"), _control("Cancel")]:
		_scroll_to(part)
		await tree.process_frame
		var rect := part.get_global_rect()
		_check(rect.size.x >= 48 and rect.size.y >= 48 or part is not Button, "%s is finger sized: %s" % [part.name, when])
		_check(rect.position.x >= safe.position.x and rect.end.x <= safe.end.x, "%s is not cut off: %s" % [part.name, when])
		_check(rect.size.x <= SafeArea.room(part).x + 1, "%s is no wider than the screen: %s" % [part.name, when])
		if rect.size.y <= scroll.size.y:
			_check(safe.encloses(rect) and _row_of(part).get_global_rect().grow(1).encloses(rect), "%s can be reached: %s" % [part.name, when])


func _new_beacon_run() -> BeaconSim:
	_sim.make_sim = func() -> Object: return BeaconSim.new()
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	hud.notice.hide()
	return _sim._sim


func _feature() -> BeaconFeature:
	for feature in screen.get_node("Features").get_children():
		if feature is BeaconFeature:
			return feature
	return null


## Whether the words of each landing zone can be seen.
func _preview_on_screen() -> Vector2:
	return _on_screen(_feature().spot.x, _feature().spot.y)


func _zone_words() -> Array:
	return view._zones.values().map(func(zone: Node) -> bool: return zone.get_child(0).visible)


## Every feature has a panel with words of its own.
func _said() -> String:
	return (_control("BeaconPanel").get_node("WordsPanel/PlacingWords") as Label).text


func _frames(count := 3) -> void:
	for frame in count:
		await tree.process_frame
