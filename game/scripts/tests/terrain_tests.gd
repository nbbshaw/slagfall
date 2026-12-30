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
