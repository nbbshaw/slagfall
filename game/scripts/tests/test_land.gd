extends "screen_test.gd"
## Generated land in place of the flat map.

var _land: RegionLand


## Measures the plain look, whatever the game uses.
func open_game() -> void:
	Looks.models = false
	Looks.land = false
	await super()


func test_off() -> void:
	var sim := _new_paused_run()
	_check(not Looks.land and not sim.on_land, "runs start on flat land unless it is switched on")
	_check(Ground.land == null and Ground.to_world(16000, 300).y == 0.0, "the flat map has no heights")


func test_mesh() -> void:
	var sim := _start_on_land()
	_land = Ground.land
	_check(sim.on_land and _land != null, "with the switch on, the run plays on land and draws it")
	var ground: Ground = screen.get_node("Ground")
	_check(ground.mesh == _land.mesh and ground.global_position == Vector3.ZERO, "the land starts at the region's corner")
	_check(ground.material_override is LandMaterial, "the land uses the ground materials")
	var risk: Texture2D = (ground.material_override as LandMaterial).get_shader_parameter("fall_risk_map")
	_check(risk != null and risk.get_image().get_data() == sim.region().fall_risk, "sheltered ground is marked")
	_check(ground.size_in_metres() == Vector2(256, 256), "the land is as large as the flat map")

	var arrays := _land.mesh.surface_get_arrays(0)
	var points: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	var normals: PackedVector3Array = arrays[Mesh.ARRAY_NORMAL]
	var region: Dictionary = sim.region()
	var same := true
	for y in 64:
		for x in 64:
			var expected := Vector3(x + 0.5, (region.heights[y * 64 + x] + 500) / 256.0, y + 0.5) * 4.0
			same = same and points[(y + 1) * 66 + x + 1].is_equal_approx(expected)
	_check(same, "each tile's middle is at its height above the pad")
	_check(_land.mesh.get_aabb().position.x == 0.0 and _land.mesh.get_aabb().end.x == 256.0, "the land reaches the region's edges")
	var normal := Vector3(
			-(region.heights[20 * 64 + 21] - region.heights[20 * 64 + 19]) / 512.0, 1.0,
			-(region.heights[21 * 64 + 20] - region.heights[19 * 64 + 20]) / 512.0).normalized()
	_check(normals[21 * 66 + 21].distance_to(normal) < 0.001, "normals come from the tiles on both sides")


## Compares the height at a place with the triangles that are drawn.
func test_heights() -> void:
	var faces := _land.mesh.get_faces()
	var worst := 0.0
	for index in range(0, faces.size(), 3):
		var a := faces[index]
		var b := faces[index + 1]
		var c := faces[index + 2]
		for shares: Vector3 in [Vector3(0.2, 0.2, 0.6), Vector3(0.7, 0.2, 0.1)]:
			var at := a * shares.x + b * shares.y + c * shares.z
			worst = maxf(worst, absf(_land.height_at(at.x, at.z) - at.y))
	_check(worst < 0.001, "the height at a place is that of the ground drawn there, not %f off" % worst)
	_check(absf(Ground.to_world(8192, 8192).y) < 0.001, "the pad is at height 0")


## A drill may stand on ground that is too steep for other buildings.
func test_steep_building() -> void:
	Looks.models = true
	var steep: BuildingShape
	var level: BuildingShape
	for y in range(4, 60, 2):
		for x in range(4, 60, 2):
			var drill := {"kind": "sulphur_drill", "x": x * 256, "y": y * 256, "width": 2, "depth": 2, "health": 60,
					"max_health": 60, "ready_at_step": 0}
			var shape := BuildingShape.new(drill)
			if steep == null and shape._drop > 5.0:
				steep = shape
			elif level == null and shape._drop < 2.0:
				level = shape
			else:
				shape.free()
				continue
			screen.add_child(shape)
			shape.update(drill, 10, 10)
	Looks.models = false
	_check(steep != null and level != null, "there is steep and level ground to try")
	_check(steep._model.depth() > steep._drop, "on a cliff it reaches the lowest ground under it")
	_check(steep._model.get_child_count() == 2 and level._model.get_child_count() == 1, "only there does it need a footing")
	_check(is_equal_approx(steep.height, level.height), "which makes it no taller")
	steep.free()
	level.free()


func test_taps() -> void:
	var missed := 0
	for place: Vector2 in [Vector2(128, 128), Vector2(60, 90), Vector2(200, 160), Vector2(158, 120), Vector2(30, 200)]:
		_camera.go_to(Vector3(place.x, 0.0, place.y))
		var on_ground := Vector3(place.x, _land.height_at(place.x, place.y), place.y)
		if _camera.ground_at(_camera.unproject_position(on_ground)).distance_to(on_ground) > 1.0:
			missed += 1
	_check(missed == 0, "a tap lands on the ground under the finger, but %d missed" % missed)
	_camera.go_to(Vector3.ZERO)
	_check(not screen.get_node("Ground").has_point(_camera.ground_at(Vector2(20, 300))), "a tap beside the land is outside the map")


func test_camera() -> void:
	_camera.go_to(Vector3(128, 0, 128))
	_check(absf(_camera._target.y) < 0.001, "the usual view is the same as over flat ground")
	var from := Vector2(600, 300)
	var to := Vector2(700, 360)
	var grabbed := _camera.ground_at(from)
	await _touch(0, from, true)
	await _slide(0, to)
	await _touch(0, to, false)
	_check(_camera.unproject_position(grabbed).distance_to(to) < 1.0, "the ground stays under the finger")
	_camera.zoom_at(Vector2(640, 360), 0.001)
	var least := INF
	for z in range(0, 257, 8):
		for x in range(0, 257, 8):
			_camera.look_at_ground(Vector3(x, 0, z))
			least = minf(least, _camera.position.y - _land.height_at(_camera.position.x, _camera.position.z))
	_check(least > 25.0, "the camera stays above the hills, not %.1f metres" % least)
	_camera.go_to(Vector3(128, 0, 128))


func test_pad() -> void:
	var middle := Ground.to_world(8192, 8192)
	var slab: MeshInstance3D = view._pad.get_child(1)
	var top := slab.global_position.y + (slab.mesh as CylinderMesh).height / 2.0
	var sunk := 0
	for z in range(-10, 11):
		for x in range(-10, 11):
			if Vector2(x, z).length() <= 10.0 and _land.height_at(middle.x + x, middle.z + z) > top:
				sunk += 1
	_check(sunk == 0, "no ground sticks out of the pad")


## Everything that shows danger must lie just above the ground, never inside it.
func test_markings() -> void:
	var sim: FakeSim = _sim._sim
	sim.state.zones = [{"zone": 1, "x": 10300, "y": 9000, "radius": 768, "likely_size": 2, "blast_radius": 1024}]
	_sim.advanced.emit(sim.steps)
	var zone: MeshInstance3D = view._zones[1]
	_check_on_land(zone, RegionView.ZONE_HEIGHT, "a landing zone")
	_check_on_land(zone.get_child(1), RegionView.ZONE_HEIGHT, "the outline of the blast")
	_check((zone.material_override as ShaderMaterial).next_pass != null, "a zone behind a hill still shows")
	_sim.event_received.emit({"type": "slag_landed", "step": sim.steps, "zone": 1, "pile": 1, "x": 10300, "y": 9000, "size": 2})
	_check_drawn_on_land(view._craters.get_child(0), LandMarking.DISC_LIFT, "a crater")
	var shield: ShieldShape = view._shields[1]
	_check_drawn_on_land(shield.get_child(1), LandMarking.RING_LIFT, "the edge of a shield")

	_sim.send({"type": "move_crew", "crew": 3, "x": 15000, "y": 3000})
	_sim.advanced.emit(sim.steps)
	orders.toggle_crew(3)
	view.draw(1.0)
	var crew: CrewShape = view._crews[3]
	_check(not crew._path.visible and crew._land_path.visible, "the way to a crew's goal follows the land")
	_check_drawn_on_land(crew.ring, LandMarking.RING_LIFT, "the ring under a chosen crew")
	_check_drawn_on_land(crew._goal, LandMarking.RING_LIFT, "the ring around a crew's goal")
	var strip: PackedVector3Array = crew._land_path.mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX]
	var sunk := 0
	for index in range(0, strip.size() - 2, 2):
		for share: float in [0.0, 0.5]:
			var middle := (strip[index] + strip[index + 1]).lerp(strip[index + 2] + strip[index + 3], share) / 2.0
			middle += crew._land_path.global_position
			if middle.y < _land.height_at(middle.x, middle.z) + LandPath.LIFT - 0.01:
				sunk += 1
	_check(strip.size() > 40 and sunk == 0, "the way never goes into a hill")
	orders.clear()


func test_the_way_round_a_cliff() -> void:
	var sim := _start_on_land()
	var crew: Dictionary = sim.state.crews[0]
	crew.merge({"x": 6400, "y": 9600, "target_x": 7680, "target_y": 7680,
			"route": [{"x": 7680, "y": 9600}, {"x": 7680, "y": 7680}]}, true)
	_sim.advanced.emit(sim.steps)
	view.draw(1.0)
	var way: LandPath = view._crews[1]._land_path
	var left := func() -> float: return (way.material_override as ShaderMaterial).get_shader_parameter("left")
	_check(is_equal_approx(left.call(), 50.0), "the way goes round the corner, not %s metres" % left.call())
	var laid := way.mesh
	# The simulation is past the corner before the crew is drawn there.
	crew.merge({"x": 7660, "y": 9600}, true)
	sim.steps += 1
	_sim.advanced.emit(sim.steps)
	crew.merge({"x": 7680, "y": 9582, "route": [{"x": 7680, "y": 7680}]}, true)
	sim.steps += 1
	_sim.advanced.emit(sim.steps)
	view.draw(0.1)
	_check(way.mesh == laid, "turning a corner lays nothing again")
	sim.steps += 1
	crew.merge({"x": 7680, "y": 8640, "route": [{"x": 7680, "y": 7680}]}, true)
	_sim.advanced.emit(sim.steps)
	view.draw(1.0)
	_check(way.mesh == laid and is_equal_approx(left.call(), 15.0), "walking on hides what is behind, and lays nothing again")
	crew.erase("route")
	crew.merge({"target_x": 9600}, true)
	_sim.advanced.emit(sim.steps)
	view.draw(1.0)
	_check(way.mesh != laid, "without a route, the way is straight")


func test_back_to_flat() -> void:
	Looks.land = false
	_new_paused_run()
	var ground: Ground = screen.get_node("Ground")
	_check(Ground.land == null and ground.mesh is PlaneMesh and ground.material_override == null, "the next flat run is flat again")
	_check(ground.position == Vector3(128, 0, 128) and view._crews[1]._land_path == null, "with the usual shapes")


func _start_on_land() -> FakeSim:
	Looks.land = true
	return _new_paused_run()


## Checks a patch of land whose points are measured from its node.
func _check_on_land(drawn: MeshInstance3D, lift: float, what: String) -> void:
	_check_points(drawn.mesh, drawn.global_position, lift, what)


## Checks a LandMarking, which places its own patch.
func _check_drawn_on_land(drawn: MeshInstance3D, lift: float, what: String) -> void:
	_check_points(drawn.mesh, (drawn.material_override as ShaderMaterial).get_shader_parameter("centre"), lift, what)


func _check_points(drawn: Mesh, from: Vector3, lift: float, what: String) -> void:
	var worst := 0.0
	for point in drawn.get_faces():
		var at := point + from
		worst = maxf(worst, absf(at.y - _land.height_at(at.x, at.z) - lift))
	_check(worst < 0.01, "%s lies on the ground, not %.2f metres off" % [what, worst])
