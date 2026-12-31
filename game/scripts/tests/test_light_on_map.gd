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
