extends "screen_test.gd"
## What the screen says about the next fall, in the trial of showers and hammer falls.


func test_nothing_while_the_trial_is_off() -> void:
	_new_paused_run()
	_check(not _control("Forecast").visible, "without a forecast, there is no line for it")


func test_shower() -> void:
	var sim := _run_with("shower", 12, 9)
	sim.state.next_fall.hidden_size = 4
	sim.state.zones = [_zone(1, 1), _zone(2, 1)]
	_sim.advanced.emit(sim.steps)
	_check(_text("Forecast") == "Shower: 12 slag in 9 pieces. One piece is huge but looks small. It breaks even a full shield.",
			"the calm says what comes: " + _text("Forecast"))
	_check(_zone_words() == ["Small?", "Small?"], "no zone gives the huge piece away: %s" % [_zone_words()])
	var list := MapTargets.new().list(sim.snapshot(), 20)
	_check("Shower: 12 slag" in list[0].text, "the list says it too: " + list[0].text)
	var zone: String = list.filter(func(entry: Dictionary) -> bool: return entry.kind == "zone")[0].text
	_check("may be the huge piece" in zone and "44 metres" in zone, "and how far the huge piece reaches: " + zone)

	sim.state.next_fall.erase("hidden_size")
	sim.state.zones.pop_back()
	_sim.event_received.emit({"type": "slag_landed", "step": 1, "zone": 2, "pile": 2, "x": 5000, "y": 5000, "size": 4})
	_sim.advanced.emit(sim.steps)
	_check(_text("Forecast").ends_with("pieces. The huge piece is down."), "it says when it is down: " + _text("Forecast"))
	_check(_text("Notice") == "The huge piece is down.", "and so does a message")
	_check(_zone_words() == ["Small or\nmedium"], "the other zones are sure again: %s" % [_zone_words()])


func test_what_follows_the_next_fall() -> void:
	var sim := _run_with("ordinary", 10, 5)
	sim.state.next_fall.then = "hammer"
	sim.state.phase = "calm"
	_sim.advanced.emit(sim.steps)
	_check(_text("Forecast").ends_with("A hammer fall follows."), "the calm says what follows: " + _text("Forecast"))
	sim.state.phase = "warning"
	_sim.advanced.emit(sim.steps)
	_check(not "follows" in _text("Forecast"), "a warning only speaks of its own fall")
	sim.state.merge({"phase": "calm", "next_fall": sim.state.next_fall.merged({"then": "ordinary"}, true)}, true)
	_sim.advanced.emit(sim.steps)
	_check(not "follows" in _text("Forecast"), "an ordinary fall is not worth words")


## A beacon can join small pieces into a huge one, and can call the huge one itself.
func test_shower_with_a_beacon() -> void:
	var sim := _run_with("shower", 12, 9)
	var called := _zone(1, 4).merged({"radius": 0}, true)
	sim.state.next_fall.hidden_size = 4
	sim.state.zones = [_zone(2, 1)]
	_sim.advanced.emit(sim.steps)
	hud.notice.hide()
	var landed := {"type": "slag_landed", "step": 1, "zone": 1, "pile": 2, "x": 5000, "y": 5000, "size": 4}
	_sim.event_received.emit(landed)
	_check(not hud.notice.visible, "a joined piece that lands is not the huge one")

	sim.state.next_fall.erase("hidden_size")
	sim.state.zones = [called, _zone(2, 1)]
	_sim.advanced.emit(sim.steps)
	_check(not "is down" in _text("Forecast"), "a called piece is not down while it falls: " + _text("Forecast"))
	sim.state.zones = [_zone(2, 1)]
	_sim.event_received.emit(landed)
	_sim.advanced.emit(sim.steps)
	_check("is down" in _text("Forecast") and "is down" in _text("Notice"), "it is once it has landed")


## Any small zone may hold the huge piece, so whatever that could reach is in danger.
func test_danger_in_a_shower() -> void:
	var sim := _run_with("shower", 12, 9)
	sim.state.shields = []
	# Out of reach of small slag, which gets 768 + 512 units far, but not of the huge piece.
	sim.state.crews[0].merge({"x": 8000, "y": 6000}, true)
	sim.state.zones = [_zone(1, 1)]
	_check(not "Slag may hit" in _crew_words(sim), "small slag does not reach this crew: " + _crew_words(sim))
	sim.state.next_fall.hidden_size = 4
	_check("Slag may hit" in _crew_words(sim), "the huge piece may: " + _crew_words(sim))
	sim.state.zones[0].radius = 0
	_check(not "Slag may hit" in _crew_words(sim), "a called zone is known to be small")
	sim.state.zones[0].radius = 768
	sim.state.damage_per_size.shield_by_blast = 10
	sim.state.shields = [{"id": 1, "x": 8000, "y": 6000, "radius": 1024, "health": 90, "max_health": 90, "ready_at_step": 0}]
	_check("may lose up to 40 health" in _crew_words(sim), "a shield may have to stop the huge piece: " + _crew_words(sim))


func _crew_words(sim: RefCounted) -> String:
	return MapTargets.new().list(sim.snapshot(), 20).filter(func(entry: Dictionary) -> bool:
		return entry.kind == "crew" and entry.id == 1)[0].text


func test_hammer() -> void:
	var sim := _run_with("hammer", 8, 3)
	_check(_text("Forecast") == "Hammer fall: 8 slag in 3 pieces.", "a hammer: " + _text("Forecast"))
	sim.state.zones = [_zone(1, 4)]
	_sim.advanced.emit(sim.steps)
	_check(_text("Forecast").ends_with("Huge slag breaks even a full shield."), "a huge piece is a warning")
	_check(_zone_words() == ["Huge or\nlarge"], "size 4 has a name")
	sim.state.damage_per_size.shield = 20
	_sim.advanced.emit(sim.steps)
	_check(not "shield" in _text("Forecast"), "it says nothing about shields that would hold")
	_sim.event_received.emit({"type": "fall_announced", "step": 1, "fall": 2, "kind": "hammer", "total_size": 8, "pieces": 3})
	_check("Hammer fall" in _text("Notice"), "a new calm announces it")


## Fifteen zones are the most that a late shower has.
func test_many_zones_on_a_small_phone() -> void:
	var sim := _run_with("shower", 20, 15)
	sim.state.next_fall.hidden_size = 4
	for id in 15:
		sim.state.zones.append(_zone(id + 1, 1, 5200 + 1500 * (id % 5), 6200 + 2000 * (id / 5)))
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		tree.root.size = size
		_sim.advanced.emit(sim.steps)
		for frame in 4:
			await tree.process_frame
		var panel := _control("StatusPanel").get_global_rect()
		_check(panel.get_area() < size.x * size.y * 0.3, "the map keeps its room at %s, not %s" % [size, panel])
		_check(panel.end.x <= size.x, "the forecast wraps at %s" % size)
	tree.root.size = Vector2i(1280, 720)


func _run_with(kind: String, total: int, pieces: int) -> RefCounted:
	var sim := _new_paused_run()
	sim.state.damage_per_size = {"pad": 15, "shield": 30, "crew": 50, "shield_by_blast": 0}
	sim.state.next_fall = {"fall": 1, "kind": kind, "total_size": total, "pieces": pieces}
	_sim.advanced.emit(sim.steps)
	return sim


func _zone_words() -> Array:
	return view._zones.values().map(func(zone: Node) -> String: return (zone.get_child(0) as MapLabel).text)


func _zone(id: int, size: int, x := 6000, y := 6000) -> Dictionary:
	return {"zone": id, "x": x, "y": y, "radius": 768, "likely_size": size, "blast_radius": 512 * size}
