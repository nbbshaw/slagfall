extends "screen_test.gd"
## Shadows and the glow of hot metal, with the finished models on generated land.


func open_game() -> void:
	Looks.models = true
	Looks.land = true
	await super()


func test_light() -> void:
	var sim := _new_paused_run()
	view.draw(0.0)
	var region_light: RegionLight = view._light
	var light := region_light._light
	var material: ShaderMaterial = screen.get_node("Ground").material_override
	_check(material.get_shader_parameter("light_map") == light.get_texture(), "the land shows the picture of light and shadow")
	_check(light._glows["pile 4"].modulate.g == 1.0, "metal that has just landed glows the most")
	_check("pile 4" in light._places, "and throws a shadow")
	_check("crew 1 0" in light._places, "a crew throws a shadow")
	_check("shield 1 0" in light._places and "pad 0" in light._places, "and so do a shield's post and the pad")

	light._changed = false
	view.draw(0.0)
	_check(not light._changed, "nothing is drawn again while nothing moves")

	sim.state.crews[0].health = 0
	_sim.advanced.emit(sim.steps)
	view.draw(0.0)
	_check(light._changed, "a crew that falls down changes its shadow")

	sim.state.shields[0].health = 0
	sim.state.upgrades = {"parts": [], "fitted": [{"on": "crew", "id": 1, "upgrade": "padded_suit"}]}
	_sim.advanced.emit(sim.steps)
	await view.get_tree().process_frame
	view.draw(0.0)
	_check("shield 1 broken 0" in light._places and "shield 1 0" not in light._places, "a shield that breaks throws another shadow")
	_check(light._places.keys().any(func(thing: String) -> bool: return thing.begins_with("crew 1 padded_suit ")), "so does a crew with an upgrade")
	_check(not light._places.keys().any(func(thing: String) -> bool: return thing.trim_prefix("crew 1 ").is_valid_int()), "and its old shadow is gone")

	# Both between two frames, so the shield has its old name and new meshes.
	for health: int in [50, 0, 50]:
		sim.state.shields[0].health = health
		_sim.advanced.emit(sim.steps)
		if health > 0:
			await view.get_tree().process_frame
			view.draw(0.0)
	_check(_all_meshes_are_there(region_light), "a shield that breaks and is repaired at once keeps its shadow")
	view._shields[1].stand.rotate_y(0.5)
	light._changed = false
	view.draw(0.0)
	_check(light._changed, "and the shadow still follows it")

	Palette.colour_blind_friendly = true
	_sim.advanced.emit(sim.steps)
	await view.get_tree().process_frame
	view.draw(0.0)
	_check(_all_meshes_are_there(region_light), "so do shields that are made again in other colours")
	Palette.colour_blind_friendly = false

	sim.state.piles.clear()
	var gone: Dictionary = sim.state.crews.pop_back()
	_sim.advanced.emit(sim.steps)
	view.draw(0.0)
	_check("pile 4" not in light._places and "pile 4" not in light._glows, "metal that is gone leaves nothing")
	_check("crew %d 0" % gone.id not in light._places, "nor does a crew that is gone")

	_sim.start(1)
	_check(view._light != region_light, "a new run starts with new light")
	Looks.models = false
	Looks.land = false
	_sim.start(1)
	_check(view._light == null, "and the plain map has none")


func test_what_features_put_on_the_land() -> void:
	Looks.models = true
	Looks.land = true
	var sim := _new_paused_run()
	var pad: Dictionary = sim.state.pad
	var generator := {"id": 1, "kind": "power_generator", "x": pad.x + 1800, "y": pad.y, "width": 1, "depth": 1,
			"health": 60, "max_health": 60, "ready_at_step": sim.steps + 20}
	var hut := generator.merged({"id": 2, "kind": "no_model_yet", "y": pad.y + 1800, "ready_at_step": 0}, true)
	sim.state.buildings = {"kinds": [], "placed": [generator, hut]}
	sim.state.beacon = {"metal_cost": 40, "reach": 1500, "hold": 5, "standing": {"x": pad.x, "y": pad.y - 2000, "takes": [],
			"size": 0, "blast_radius": 0, "largest_size": 0, "largest_blast_radius": 0, "would_hurt_pad": false}}
	var sides := []
	for health: int in [60, 25, 20, 0]:
		sides.append({"side": sides.size(), "x": pad.x + 768, "y": pad.y + 300 * sides.size(), "health": health,
				"traps_with": null, "would_trap_with": null, "slag": null})
	sim.state.walls = {"max_health": 60, "most_without_trap": 20, "trapped_sizes": 2, "damage_per_size": 10, "crumbles": 40,
			"metal_per_second": 2, "health_per_metal": 1, "health_per_slag_metal": 2, "leans_to": null, "sides": sides}
	var enemy := {"id": 7, "kind": "marcher", "x": pad.x, "y": pad.y + 2500, "at_pad": false, "health": 100, "max_health": 100}
	sim.state.waves = {"coming": null, "here": null, "phase_waits_until_step": null, "enemies": [enemy], "reach": 384,
			"pad_damage_per_second": 1, "crew_damage_per_second": 5, "damage_per_size": 50, "crew_hits_for_per_second": 3}
	_draw_all(sim)
	var light: GroundLight = view._light._light
	var shown := func(words: String) -> bool:
		return light._places.keys().any(func(thing: String) -> bool: return thing.begins_with(words))
	_check(shown.call("building 1  "), "a building that is not ready is a plain foundation, and throws a shadow")
	_check(shown.call("building 2  "), "so is a kind that has no model")
	_check(shown.call("beacon"), "the beacon throws one")
	for model: Array in [[0, WallShape.WHOLE], [1, WallShape.CRACKED], [2, WallShape.LOW]]:
		_check(shown.call("wall %d %s" % model), "a wall shows how strong it is: %s" % model[1])
	_check(not shown.call("wall 3"), "and a side without a wall shows nothing")
	_check("enemy 7" in light._places, "an enemy throws a shadow")

	sim.state = sim.state.duplicate(true)
	sim.state.buildings.placed[0].ready_at_step = 0
	sim.state.buildings.placed[1].health = 0
	sim.state.waves.enemies = []
	_draw_all(sim)
	_check(shown.call("building 1 res://art/buildings/generator.glb"), "one that is ready shows its model")
	_check("enemy 7" not in light._places, "an enemy that is gone leaves nothing")
	sim.state = sim.state.duplicate(true)
	sim.state.buildings.placed[0].health = 0
	sim.state.buildings.placed.pop_back()
	_draw_all(sim)
	_check(shown.call("building 1 res://art/buildings/generator_broken.glb"), "and a broken one its broken model")
	_check(not shown.call("building 2"), "one that is removed leaves nothing")

	sim.state = sim.state.duplicate(true)
	sim.state.buildings.kinds = [{"kind": "ground_gun", "width": 2, "depth": 2, "price": {"metal": 10, "rare_metal": 0},
			"build_seconds": 1, "max_health": 40, "damage_per_size": 20, "setup_seconds": 10, "reach": 2048, "damage_per_second": 10}]
	sim.state.buildings.placed = [hut.merged({"id": 3, "kind": "ground_gun", "health": 40, "max_health": 40,
			"setup_steps_left": 100, "target": null, "ready_at_step": 0}, true)]
	_draw_all(sim)
	_check(shown.call("building 3 res://art/defences/ground_gun_packed.glb"), "a gun that is not set up lies packed")
	_check(not shown.call("building 3 top"), "without the part that turns")
	sim.state = sim.state.duplicate(true)
	sim.state.buildings.placed[0].setup_steps_left = 0
	_draw_all(sim)
	_check(shown.call("building 3 res://art/defences/ground_gun_base.glb") and shown.call("building 3 top"),
			"and one that is set up throws the shadow of its base and its top")

	view._land_slag(Ground.to_world(pad.x + 3000, pad.y), 2)
	_check(light._pits.size() == 1 and view._slag._crater_count == 0, "a crater is painted on the land")
	Looks.models = false
	Looks.land = false
	_sim.start(1)


func test_every_building_model_is_there() -> void:
	for kind in BuildingShape.MODELS:
		for end: String in [".glb", "_broken.glb"]:
			_check(ResourceLoader.exists(BuildingShape.MODELS[kind] + end), "%s has a model %s" % [kind, end])


func _draw_all(sim: FakeSim) -> void:
	_sim.advanced.emit(sim.steps)
	_sim.frame_passed.emit(1.0)


func _all_meshes_are_there(light: RegionLight) -> bool:
	return light._parts.values().all(func(meshes: Array) -> bool: return RegionLight._are_there(meshes))
