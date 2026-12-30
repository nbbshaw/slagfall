extends SceneTree
## Checks the look of weather on its own, without the main scene.
## Run: godot --headless --path game --script res://scripts/tests/weather_tests.gd

const SIZE := Vector2(256, 256)

var _failed := 0


func _initialize() -> void:
	await process_frame
	Motion.reduced = true
	var fog := AcidFog.new(SIZE)
	root.add_child(fog)
	_check(not fog.visible, "no fog before it is forecast")
	fog.forecast()
	_check(fog.visible, "a forecast shows")
	_check(_shown(fog).is_empty(), "while it is forecast, no bar lies on the map")
	fog.arrive()
	var everywhere := _shown(fog)
	_check(everywhere.size() > 300, "fog covers the map once it is here")

	var circles: Array[Vector3] = [Vector3(128, 128, 10), Vector3(140, 128, 16)]
	fog.set_clear(circles)
	_check(not fog.edge_bars.is_empty(), "bars run around the clear ground")
	for bar in fog.edge_bars:
		for circle in circles:
			_check(Vector2(bar.origin.x - circle.x, bar.origin.z - circle.y).length() >= circle.z, "no edge runs through clear ground")
	_check(_shown(fog).size() < everywhere.size(), "clear ground has fewer bars")
	fog.set_clear([] as Array[Vector3])
	_check(_shown(fog).size() == everywhere.size(), "fog comes back when a shield fails")

	_check(AcidFog.HEIGHT > RegionView.CRATER_HEIGHT and AcidFog.HEIGHT < RegionView.ZONE_HEIGHT, "fog lies under landing zones")
	_check(AcidFog.SHADER.code.contains("MOST_CLEAR = %d;" % AcidFog.MOST_CLEAR), "the shader takes as many clear circles")
	fog.leave()
	_check(not fog.visible, "nothing is left once it has gone")
	fog.free()
	_check_kinds()
	print("Failed checks: %d" % _failed)
	quit(1 if _failed else 0)


func _check_kinds() -> void:
	var gale := Gale.new(SIZE, Vector2(0.6, 0.8))
	var kinds: Array[GroundWeather] = [ColdSnap.new(SIZE), DustStorm.new(SIZE), gale, SporeBloom.new(SIZE), SolarFlare.new(SIZE)]
	for weather in kinds:
		var kind: String = weather.get_script().get_global_name()
		root.add_child(weather)
		weather.forecast()
		_check(weather.visible and _shown(weather).is_empty(), kind + " waits outside the map")
		weather.arrive()
		_check(_shown(weather).size() > 300, kind + " covers the map once it is here")
		var many := (weather.get_child(0) as MultiMeshInstance3D).multimesh
		_check(many.mesh.get_faces().size() / 3 <= 70, kind + " has few triangles")
		_check(many.mesh.get_aabb().size.y < 0.01, kind + " lies flat")
		var outlines: Array[Vector3] = [Vector3(100, 100, 16)]
		weather.keep_off(outlines)
		_check(weather._material.get_shader_parameter("outline_count") == 1, kind + " keeps off the outline of a blast")
	for mark in gale.marks:
		if not mark.basis.x.normalized().is_equal_approx(Vector3(0.6, 0.0, 0.8)):
			_check(false, "an arrow does not point where the wind blows")
			break
	_check(GroundWeather.SHADER.code.contains("MOST_OUTLINES = %d;" % GroundWeather.MOST_OUTLINES), "the shader takes as many outlines")
	for weather in kinds:
		weather.leave()
		_check(not weather.visible, "nothing is left once it has gone")
		weather.free()


## The middle of each mark that the shader draws on the map. This repeats the shader's own rules.
func _shown(weather: GroundWeather) -> Array[Vector2]:
	var material: ShaderMaterial = (weather.get_child(0) as MultiMeshInstance3D).material_override
	var reach: float = material.get_shader_parameter("reach")
	var count: Variant = material.get_shader_parameter("clear_count")
	var circles: Array = material.get_shader_parameter("clear_circles").slice(0, count) if count else []
	var found: Array[Vector2] = []
	for bar in weather.marks:
		var at := Vector2(bar.origin.x, bar.origin.z)
		var inside := minf(minf(at.x, at.y), minf(SIZE.x - at.x, SIZE.y - at.y))
		if inside >= 0.0 and inside < reach and circles.all(
				func(circle: Vector4) -> bool: return at.distance_to(Vector2(circle.x, circle.y)) > circle.z + 2.0):
			found.append(at)
	return found


func _check(passed: bool, what: String) -> void:
	if not passed:
		_failed += 1
		push_error("Failed: " + what)
