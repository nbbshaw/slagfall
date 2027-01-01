extends "screen_test.gd"
## The list of what can be chosen on the map, and choosing from it without a tap.

var _targets := MapTargets.new()


func test_every_kind_is_listed() -> void:
	var sim := _new_paused_run()
	sim.state.zones = [_zone(1, 8192, 12000, 3), _zone(2, 2000, 2000, 1)]
	var kinds := _list(sim).map(func(target: Dictionary) -> String: return "%s %d" % [target.kind, target.id])
	_check(kinds == ["pad 0", "crew 1", "crew 2", "crew 3", "shield 1", "zone 1", "zone 2", "pile 4"],
			"everything is listed in order: %s" % [kinds])
	sim.advance(40)
	sim.state.crews[0].x = 100
	var later := _list(sim).map(func(target: Dictionary) -> String: return "%s %d" % [target.kind, target.id])
	_check(later == kinds, "the order stays when things move")
	_check(_targets.list({}, 20).is_empty(), "there is nothing to list before a run")


func test_words() -> void:
	var sim := _new_paused_run()
	_check(_words(sim, "pad") == "Outpost. Health 100 of 100.", "the pad: " + _words(sim, "pad"))
	_check(_words(sim, "crew", 1) == "Crew 1, Flint, is waiting. Health 100 of 100.\nIt is 30 metres south-west of the outpost.",
			"a crew: " + _words(sim, "crew", 1))
	_check("Very hot pile with 20 metal and 17 rare metal. Only 11 rare in about 10 seconds" in _words(sim, "pile", 4),
			"metal: " + _words(sim, "pile", 4))
	_check("Shield 1 is working. Health 90 of 100.\nIt is 35 metres north of the outpost." == _words(sim, "shield", 1),
			"a shield: " + _words(sim, "shield", 1))
	sim.state.shields[0].ready_at_step = 141
	_check("ready in about 10 seconds" in _words(sim, "shield", 1), "a shield that is setting up")
	sim.state.shields[0].health = 0
	_check("is broken" in _words(sim, "shield", 1), "a broken shield")
	var crew: Dictionary = sim.state.crews[0]
	for state: Array in [["move", "is moving"], ["shelter", "on its way to shelter"], ["gather", "is gathering"],
			["repair_pad", "repairing the outpost"], ["repair_shield", "repairing a shield"]]:
		crew.task = state[0]
		crew.target_x = crew.x + 500
		_check(state[1] in _words(sim, "crew", 1), "a crew's task: " + _words(sim, "crew", 1))
	crew.task = "shelter"
	crew.target_x = crew.x
	_check("is safe" in _words(sim, "crew", 1), "a sheltered crew")
	crew.health = 40
	_check("is safe in the shelter and heals" in _words(sim, "crew", 1), "a hurt one: " + _words(sim, "crew", 1))
	crew.health = 0
	_check("is down." in _words(sim, "crew", 1), "a crew that is down")
	crew.can_be_treated = true
	_check("treated for 5 rare metal" in _words(sim, "crew", 1), "a crew that can be treated")
	var pile: Dictionary = sim.state.piles[0]
	for heat in 4:
		pile.heat = heat
		for cools: Variant in [null, 200]:
			if heat > 0 or cools == null:
				pile.cools_at_step = cools
				_check_whole(_words(sim, "pile", 4))
	pile.rare_metal = 0
	_check("20 metal, and no rare metal" in _words(sim, "pile", 4), "metal with nothing rare in it")


func test_rough_zones() -> void:
	var sim := _new_paused_run()
	var zone := _zone(1, 8192, 12000, 2)
	sim.state.zones = [zone]
	var plain := _words(sim, "zone", 1)
	zone.merge({"radius": 1536, "rough": true}, true)
	var rough := _words(sim, "zone", 1)
	_check("only a rough area" in rough and "Medium slag" in rough, "a rough area says so: " + rough)
	_check_whole(rough)
	zone.erase("rough")
	zone.merge({"radius": 768, "lands_at_step": sim.steps + 10 * sim.steps_per_second()}, true)
	var exact := _words(sim, "zone", 1)
	_check("rough" not in exact and "lands in about 10 seconds" in exact, "an exact one says when: " + exact)
	_check(exact.replace(" It lands in about 10 seconds.", "") == plain, "and is like any other besides")
	_check_whole(exact)


func test_directions() -> void:
	var sim := _new_paused_run()
	var pad: Dictionary = sim.state.pad
	for way: Array in [["north", 0, -1], ["north-east", 1, -1], ["east", 1, 0], ["south-east", 1, 1],
			["south", 0, 1], ["south-west", -1, 1], ["west", -1, 0], ["north-west", -1, -1]]:
		var text := _targets.where(pad.x + way[1] * 2560, pad.y + way[2] * 2560, pad)
		_check(" %s of the outpost" % way[0] in text, "%s: %s" % [way[0], text])
		_check_whole(text)
	_check(_targets.where(pad.x + 600, pad.y, pad) == "It is at the outpost.", "on the pad")


func test_danger() -> void:
	var sim := _new_paused_run()
	for size in [1, 2, 3, 4]:
		sim.state.zones = [_zone(1, 5500 + 1500, 9500, size)]
		_check("hurts crews up to %d metres" % (12 + 8 * size) in _words(sim, "zone", 1), "how far size %d reaches" % size)
	_check("Slag may hit this crew" in _words(sim, "crew", 1), "a crew inside a zone")
	_check("Slag may hit the outpost" in _words(sim, "pad"), "the pad inside a zone's reach")
	_check(not "Slag" in _words(sim, "shield", 1), "a shield far from it")
	sim.state.shields[0].merge({"x": 7000, "y": 9500}, true)
	_check("may land on this shield" in _words(sim, "shield", 1), "a shield under it")
	_check("but a working shield covers it" in _words(sim, "crew", 1), "a covered crew")
	sim.state.zones.append(_zone(2, 7000, 9500, 1))
	sim.state.damage_per_size = {"shield_by_blast": 15}
	_check("may lose about 60 health" in _words(sim, "crew", 1), "what the largest slag near it costs the shield")
	sim.state["upgrades"] = {"parts": [{"upgrade": "tuned_dome", "damage_per_size": 24, "blast_damage_per_size": 12}],
			"fitted": [{"on": "shield", "id": 1, "upgrade": "tuned_dome"}]}
	_check("may lose about 48 health" in _words(sim, "crew", 1), "and less with a better dome")
	sim.state.erase("upgrades")
	sim.state.shields[0].health = 60
	_check("has only 60 health left" in _words(sim, "crew", 1), "a shield that is too weak")
	sim.state.shields[0].ready_at_step = 50
	_check("no working shield covers it" in _words(sim, "crew", 1), "a shield that is not ready covers nothing")
	sim.state.crews[0].task = "shelter"
	_check(not "Slag" in _words(sim, "crew", 1), "a sheltered crew is in no danger")


## A pick must do exactly what a tap on the same thing does, also while paused.
func test_a_pick_does_what_a_tap_does() -> void:
	var sim := _new_paused_run()
	await tree.process_frame
	# What the shelter does is said once in a run, so a tap would hear it and the pick would not.
	screen._told_of_shelter = true
	var kinds := ["pad", "crew", "shield", "pile"]
	var starts: Array[Callable] = [orders.clear, orders.toggle_crew.bind(2), orders.toggle_new_shield,
			func() -> void: orders.pick(_find(sim, "shield", 1))]
	for start in starts.size():
		for kind: String in kinds:
			if start == 0 and kind == "pad":
				# Nothing is chosen, so both do nothing. The next test covers it.
				continue
			var results: Array = []
			for by_tap: bool in [true, false]:
				orders.clear()
				starts[start].call()
				var target := _find(sim, kind, 3 if kind == "crew" else 0)
				sim.command = {}
				hud.notice.hide()
				if by_tap:
					await _tap(_on_screen(target.x, target.y))
				else:
					orders.pick(target)
				var command: Dictionary = sim.command.duplicate()
				# A tap lands within a few units of the place.
				for axis in ["x", "y"]:
					if axis in command:
						command[axis] = roundi(command[axis] / 100.0)
				results.append([command, orders.choice, orders.chosen, _text("Notice"), _control("NoticePanel").visible])
			_check(results[0] == results[1], "%s after start %d: %s" % [kind, start, results])
			_check(_sim.paused, "a pick does not end a pause")


func test_picks_without_a_thing() -> void:
	var sim := _new_paused_run()
	orders.toggle_crew(2)
	orders.pick({"kind": "zone", "id": 1, "x": 9000, "y": 9100})
	_check(sim.command.type == "move_crew" and sim.command.x == 9000 and sim.command.y == 9100, "a zone is a place to go")
	orders.clear()
	_check(not orders.pick({"kind": "place", "id": 0, "x": 9000, "y": 9100}), "a place means nothing without a choice")
	_check(orders.pick({"kind": "pile", "id": 99, "x": 0, "y": 0}), "metal that is gone gets an answer")
	_check("metal is gone" in _text("Notice"), "it says that the metal is gone")


func _zone(id: int, x: int, y: int, size: int) -> Dictionary:
	return {"zone": id, "x": x, "y": y, "radius": 768, "likely_size": size, "blast_radius": 512 * size}


func _list(sim: FakeSim) -> Array[Dictionary]:
	return _targets.list(sim.snapshot(), sim.steps_per_second())


## The first target of a kind, or the one with this id.
func _find(sim: FakeSim, kind: String, id := 0) -> Dictionary:
	for target in _list(sim):
		if target.kind == kind and (id == 0 or target.id == id):
			return target
	return {}


func _words(sim: FakeSim, kind: String, id := 0) -> String:
	var text: String = _find(sim, kind, id).text
	_check_whole(text)
	return text


func _check_whole(text: String) -> void:
	_check(not "accessibility." in text and not "{" in text, "every key and blank is filled in: " + text)
