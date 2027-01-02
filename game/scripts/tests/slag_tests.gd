extends SceneTree
## Checks the slag effects on their own, without the main scene.
## Run: godot --headless --path game --script res://scripts/tests/slag_tests.gd

const HERE := Vector3(100, 0, 100)

var _failed := 0


func _initialize() -> void:
	await process_frame
	_test_flash_limit()
	_test_shared_limit()
	_test_reduced_motion()
	_test_ring_reach()
	_test_particle_limit()
	_test_piles()
	_test_friendly_colours()
	_test_craters()
	_test_sun()
	await _test_nothing_lingers()
	print("Failed checks: %d" % _failed)
	quit(1 if _failed else 0)


func _test_flash_limit() -> void:
	FlashLimit.reset()
	var allowed := 0
	for time in 6:
		allowed += int(FlashLimit.allow(800 + time * 10))
	_check(allowed == 3, "six flashes together become three")
	_check(not FlashLimit.allow(1100), "a new second on the clock does not start a new count")
	_check(not FlashLimit.allow(1900), "the limit holds for just over a second")
	_check(FlashLimit.allow(1901), "a flash is allowed once the first is old enough")
	_check(not FlashLimit.allow(1902), "only as many as have run out are allowed")


func _test_shared_limit() -> void:
	var effects := _new_effects()
	for landing in 2:
		effects.land(HERE, 2, 16.0)
	for stopped in 3:
		effects.stop(HERE, 2, HERE, 16.0)
	_check(_count(effects, [&"flash"]) == 3, "landings and shields share three flashes")
	_check(_count(effects, [&"streak", &"dim_streak"]) == 5, "slag over the limit still shows its streak")
	var wide := 0
	for drawn: MeshInstance3D in effects.find_children("*", "MeshInstance3D", true, false):
		wide += int(drawn.mesh in [SlagEffects._shape(&"streak"), SlagEffects._shape(&"dim_streak")] and drawn.scale.x > 1.0)
	_check(wide == 3, "but a thin one, because a wide one is bright enough to count, not %d wide" % wide)
	var hot := 0
	for burst: CPUParticles3D in effects.find_children("*", "CPUParticles3D", true, false):
		hot += int(burst.color_ramp != null)
	_check(hot == 1, "sparks fly from one impact at a time, not from %d" % hot)
	_check(_count(effects, [&"ring"]) == 2, "each landing that flashes has a bright ring")
	_check(_count(effects, [&"dim_shield_ring"]) == 3, "and the ring of a burst is always dim")
	for colour: Color in [Palette.SLAG, Palette.SLAG_DULL, Palette.SHIELD, Palette.FRIENDLY[Palette.SHIELD]]:
		var light := SlagEffects.dimmed(colour).srgb_to_linear().get_luminance()
		_check(light < 0.1, "a dimmed colour is too dark to be part of a flash, not %f" % light)
	effects.free()


func _test_reduced_motion() -> void:
	var effects := _new_effects()
	Motion.reduced = true
	effects.land(HERE, 3, 24.0)
	effects.stop(HERE, 3, HERE, 16.0)
	effects.show_piles([_pile(3)])
	effects.show_piles([_pile(2)])
	_check(_count(effects, [&"flash"]) == 0, "reduced motion has no flashes")
	_check(effects.find_children("*", "CPUParticles3D", true, false).is_empty(), "and nothing that flies")
	_check(_find(effects, &"ring").scale.x == 24.0, "its ring stands at the full blast radius")
	_check(_count(effects, [&"puff"]) == 1, "and it has a still puff")
	Motion.reduced = false
	effects.free()


func _test_ring_reach() -> void:
	var effects := _new_effects()
	effects.land(HERE, 2, 16.0)
	var ring := _find(effects, &"ring")
	for tween in get_processed_tweens():
		tween.custom_step(0.5)
	_check(is_equal_approx(ring.scale.x, 16.0), "the ring stops at the blast radius, not %f" % ring.scale.x)
	_check(is_equal_approx(ring.mesh.get_aabb().end.x, 1.0), "the ring's own radius is 1")
	effects.free()


func _test_particle_limit() -> void:
	var effects := _new_effects()
	for landing in 40:
		# As if every landing were allowed its flash.
		FlashLimit.reset()
		effects.land(HERE, 3, 24.0)
	var alive := 0
	for burst: CPUParticles3D in effects.find_children("*", "CPUParticles3D", true, false):
		alive += burst.amount
	_check(alive == SlagEffects.MOST_PARTICLES, "never more than 200 particles, not %d" % alive)
	effects.free()


func _test_piles() -> void:
	var effects := _new_effects()
	for heat: int in [3, 2, 1, 0]:
		effects.show_piles([_pile(heat)])
		for other in SlagEffects.HEATS:
			var shown := effects._lumps[other].multimesh.visible_instance_count
			_check(shown == int(other == heat), "a pile at heat %d is drawn once" % heat)
	_check(effects.find_children("*", "CPUParticles3D", true, false).size() == 3, "crust falls at each drop in heat")
	effects.show_piles([_pile(0)])
	_check(effects.find_children("*", "CPUParticles3D", true, false).size() == 3, "and not when heat stays the same")
	effects.free()


func _test_friendly_colours() -> void:
	var effects := _new_effects()
	effects.show_piles([_pile(1)])
	var usual := effects._lumps[1].multimesh.mesh
	Palette.colour_blind_friendly = true
	effects.show_piles([_pile(1)])
	for heat: int in [0, 1]:
		var material: ShaderMaterial = effects._lumps[heat].multimesh.mesh.surface_get_material(0)
		_check(_has_colour(material, Palette.slag(heat)), "the pile at heat %d has its friendly colour" % heat)
	var friendly_ring := SlagEffects._shape(&"shield_ring")
	Palette.colour_blind_friendly = false
	effects.show_piles([_pile(1)])
	_check(effects._lumps[1].multimesh.mesh == usual, "turning it off brings the usual model back")
	_check(SlagEffects._shape(&"shield_ring") != friendly_ring, "and the usual shapes")
	effects.free()


func _has_colour(material: ShaderMaterial, colour: Color) -> bool:
	for colours: StringName in [&"palette", &"glow"]:
		var texture: Texture2D = material.get_shader_parameter(colours)
		var image := texture.get_image()
		for y in image.get_height():
			for x in image.get_width():
				if image.get_pixel(x, y).is_equal_approx(colour):
					return true
	return false


func _test_craters() -> void:
	var effects := _new_effects()
	effects.stop(HERE, 2, HERE, 16.0)
	_check(effects._craters.multimesh.visible_instance_count == 0, "stopped slag leaves no crater")
	for landing in SlagEffects.MOST_CRATERS + 5:
		effects.add_crater(HERE, 3)
	_check(effects._craters.multimesh.visible_instance_count == SlagEffects.MOST_CRATERS, "old craters make room")
	effects.clear()
	effects.add_crater(HERE, SlagEffects.HUGE)
	var place := effects._craters.multimesh.get_instance_transform(0)
	var top := (place * SlagShapes.crater().get_aabb()).end.y
	_check(top < RegionView.ZONE_HEIGHT, "the highest rim, at %f, stays below a landing zone" % top)
	effects.clear()
	_check(effects._craters.multimesh.visible_instance_count == 0, "a new run starts without craters")
	effects.free()


## The crater's outer slopes, the only light part of it, and the puffs over hot metal.
func _test_sun() -> void:
	var sun := Vector2(GroundLight.SUN.x, GroundLight.SUN.z)
	for shape: ArrayMesh in [SlagShapes.crater(), SlagShapes.heat_puffs(1)]:
		var arrays := shape.surface_get_arrays(0)
		var corners: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
		var colours: PackedColorArray = arrays[Mesh.ARRAY_COLOR]
		var middle := shape.get_aabb().get_center()
		var light := {true: [], false: []}
		for index in corners.size():
			var out := Vector2(corners[index].x - middle.x, corners[index].z - middle.z)
			if out.length() > 0.75 * shape.get_aabb().size.x / 2.0 and absf(out.normalized().dot(sun.normalized())) > 0.5:
				light[out.dot(sun) > 0.0].append(colours[index].get_luminance())
		var bright: float = light[true].max()
		var dark: float = light[false].max()
		_check(bright > dark, "the side towards the sun is lighter, %.3f against %.3f" % [bright, dark])


func _test_nothing_lingers() -> void:
	for reduced: bool in [false, true]:
		var effects := _new_effects()
		Motion.reduced = reduced
		effects.land(HERE, 3, 24.0)
		effects.stop(HERE, 3, HERE, 16.0)
		await create_timer(2.0).timeout
		await process_frame
		_check(effects._impacts.get_child_count() == 0, "everything but the crater is gone in 2 seconds")
		effects.free()
	Motion.reduced = false


func _new_effects() -> SlagEffects:
	FlashLimit.reset()
	var effects := SlagEffects.new()
	root.add_child(effects)
	return effects


func _pile(heat: int) -> Dictionary:
	return {"id": 1, "x": 6400, "y": 6400, "size": 2, "heat": heat}


func _count(effects: SlagEffects, shapes: Array[StringName]) -> int:
	var count := 0
	for drawn: MeshInstance3D in effects.find_children("*", "MeshInstance3D", true, false):
		for shape in shapes:
			count += int(drawn.mesh == SlagEffects._shape(shape))
	return count


func _find(effects: SlagEffects, shape: StringName) -> MeshInstance3D:
	for drawn: MeshInstance3D in effects.find_children("*", "MeshInstance3D", true, false):
		if drawn.mesh == SlagEffects._shape(shape):
			return drawn
	return null


func _check(passed: bool, what: String) -> void:
	if not passed:
		_failed += 1
		printerr("FAILED: " + what)
