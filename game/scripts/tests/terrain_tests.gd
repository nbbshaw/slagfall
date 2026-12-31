extends SceneTree
## Checks the ground material against the planet generator, and the rocks against the art guide.
## Run: godot --headless --path game --script res://scripts/tests/terrain_tests.gd

const GENERATOR := "res://../crates/planet/src/region.rs"
const ROCKS: Array[String] = ["rock_small", "rock_large", "rocks_wide", "rocks_pointed"]
const MOST_TRIANGLES := 500
const MOST_METRES_TALL := 1.0

var _failed := 0


func _initialize() -> void:
	_test_kinds()
	_test_new_land()
	_test_shelter()
	_test_ground_light()
	for rock in ROCKS:
		_test_rock(rock)
	print("Failed checks: %d" % _failed)
	quit(1 if _failed else 0)


func _test_kinds() -> void:
	var source := FileAccess.get_file_as_string(ProjectSettings.globalize_path(GENERATOR))
	var kinds := source.get_slice("pub enum Ground {", 1).get_slice("\n}", 0)
	var names: Array[String] = []
	for found in RegEx.create_from_string("(?m)^    (\\w+) = (\\d+),").search_all(kinds):
		_check(int(found.get_string(2)) == names.size(), "ground numbers count up from 0")
		names.append(found.get_string(1))
	_check(not names.is_empty(), "the generator's ground numbers can be read")
	# The look of a kind may be ready before the generator makes it.
	var drawn := LandMaterial.COLOURS.size()
	_check(LandMaterial.COLOURS.keys().slice(0, names.size()) == names, "every kind of ground has its colours, in the same order")
	_check(LandMaterial.PATTERNS.get_layers() == drawn, "every kind of ground has a pattern")
	_check("const int KINDS = %d;" % drawn in LandMaterial.SHADER.code, "the shader knows every kind")


func _test_new_land() -> void:
	var material := LandMaterial.new(PackedByteArray([0, 1, 2, 0]), 2)
	material.show_ground(PackedByteArray([2, 1, 0, 0, 0, 0, 0, 0, 1]), 3)
	var map: Image = material.get_shader_parameter("ground_map").get_image()
	_check(map.get_size() == Vector2i(3, 3), "a live material takes land of another size")
	_check(map.get_data() == PackedByteArray([2, 1, 0, 0, 0, 0, 0, 0, 1]), "and keeps its ground numbers")


func _test_ground_light() -> void:
	var light := GroundLight.new(256.0)
	root.add_child(light)
	var box := BoxMesh.new()
	box.size = Vector3(4.0, 6.0, 4.0)
	light.show_shadow(1, box, Transform3D(Basis.IDENTITY, Vector3(100.0, 0.0, 50.0)))
	var shadow := Transform2D(0.0, Vector2(100.0, 50.0)) * light._outlines[1]
	_check(Geometry2D.is_point_in_polygon(Vector2(100.0, 50.0), shadow), "a shadow starts under the thing itself")
	_check(Geometry2D.is_point_in_polygon(Vector2(105.0, 48.5), shadow), "and falls away from the sun")
	_check(not Geometry2D.is_point_in_polygon(Vector2(95.0, 51.5), shadow), "and not towards it")
	var outline := light._outlines[1].duplicate()
	light._changed = false
	light.show_shadow(1, box, Transform3D(Basis.IDENTITY, Vector3(100.0, 0.0, 50.0)))
	_check(not light._changed, "what has not moved is not drawn again")
	light.show_shadow(1, box, Transform3D(Basis.IDENTITY, Vector3(101.0, 0.0, 50.0)))
	_check(light._changed, "and what has moved is")
	var low := BoxMesh.new()
	low.size = Vector3(4.0, 1.0, 4.0)
	light.show_shadow(1, low, Transform3D(Basis.IDENTITY, Vector3(101.0, 0.0, 50.0)))
	_check(light._outlines[1] != outline, "what has changed its shape gets another shadow")
	light.show_glow(2, Vector3(20.0, 0.0, 30.0), 8.0, 3)
	_check(light._glows[2].position == Vector2(20.0, 30.0), "metal glows where it lies")
	light.show_glow(2, Vector3(20.0, 0.0, 30.0), 8.0, 0)
	_check(light._glows[2].modulate.g == 0.0, "and cold metal does not glow")
	light.add_crater(Vector3(60.0, 0.0, 70.0), 4.0)
	_check(light._pits == [Vector3(60.0, 70.0, 4.0)], "a crater is painted where slag came down")
	var picture := GroundLight._crater().get_image()
	_check(picture.get_pixel(32, 32).b == 1.0 and picture.get_pixel(0, 32).b == 0.0, "with a floor in the middle and nothing at the edge")
	for more in GroundLight.MOST_CRATERS:
		light.add_crater(Vector3.ZERO, 4.0)
	_check(light._pits.size() == GroundLight.MOST_CRATERS, "and old craters make room")
	light.clear()
	_check(light._pits.is_empty(), "a new run starts without craters")
	_check(light._places.is_empty() and light._outlines.is_empty() and light._glows.is_empty(), "nothing is left of what is gone")
	light.free()
	var drawn := FileAccess.get_file_as_string("res://../art-source/terrain.py")
	var sun := GroundLight.SUN
	_check("SUN = (%.3f, %.3f, %.3f)" % [sun.x, sun.z, sun.y] in drawn, "the ground's patterns are lit by the same sun")
	var screen: Node = load("res://scenes/region/region_screen.tscn").instantiate()
	_check(screen.get_node("Sun").basis.z.angle_to(sun) < 0.01, "and so is the region")
	screen.free()


func _test_shelter() -> void:
	var material := LandMaterial.new(PackedByteArray([0, 1, 2, 0]), 2)
	_check(material.get_shader_parameter("fall_risk_map") == null, "land without fall risk marks no shelter")
	material.show_ground(PackedByteArray([0, 1, 2, 0]), 2, PackedByteArray([96, 48, 24, 255]))
	var map: Image = material.get_shader_parameter("fall_risk_map").get_image()
	_check(map.get_data() == PackedByteArray([96, 48, 24, 255]), "the material keeps the fall risk of each tile")
	var risk := PackedByteArray([24, 24, 24, 24])
	material.show_ground(PackedByteArray([0, 4, 2, 7]), 2, risk)
	map = material.get_shader_parameter("fall_risk_map").get_image()
	_check(map.get_data() == PackedByteArray([24, LandMaterial.MOLTEN_RISK, 24, 24]), "molten slag is never marked as shelter")
	_check(risk == PackedByteArray([24, 24, 24, 24]), "and the caller's fall risk is left alone")
	material.show_ground(PackedByteArray([0]), 1)
	_check(material.get_shader_parameter("fall_risk_map") == null, "new land drops the old land's shelter")


func _test_rock(rock: String) -> void:
	var scene: Node = load("res://art/terrain/%s.glb" % rock).instantiate()
	var drawn := scene.find_children("*", "MeshInstance3D", true, false)
	_check(drawn.size() == 1 and drawn[0].mesh.get_surface_count() == 1, "%s has one material" % rock)
	var mesh: Mesh = drawn[0].mesh
	_check(mesh.get_faces().size() / 3 <= MOST_TRIANGLES, "%s is light enough for a crowd" % rock)
	_check(mesh.get_aabb().end.y <= MOST_METRES_TALL, "%s hides nothing behind it" % rock)
	_check(absf(mesh.get_aabb().position.y) < 0.01, "%s stands on the ground" % rock)
	scene.free()


func _check(passed: bool, what: String) -> void:
	if not passed:
		_failed += 1
		printerr("FAILED: %s" % what)
