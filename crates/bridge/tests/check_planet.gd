extends SceneTree
## Make real planets through Godot, to check that their land crosses over unharmed.
## Run: godot --headless --path game --script ../crates/bridge/tests/check_planet.gd

const TIME_LIMIT := 60.0
const REGION_METRES := 256.0

var _failed := 0


func _initialize() -> void:
	# A script error ends this function early and would leave Godot running for ever.
	create_timer(TIME_LIMIT).timeout.connect(_give_up)
	# ClassDB, because this script must still load when the library is missing.
	var planet: Object = ClassDB.instantiate(&"SlagfallPlanet")
	if planet == null:
		printerr("The Rust library is not loaded.")
		quit(1)
		return
	_expect(planet.facts().is_empty(), "there are no facts before the start")
	_expect(planet.poll().is_empty(), "nothing arrives before the start")
	_expect(planet.region_towards(Vector3.UP) == -1, "there is no region before the start")
	_expect(not planet.start_region(0), "no land is made before the start")
	for wrong: String in ["", "one", "1.5", "99999999999999999999"]:
		_expect(not planet.start(wrong, 1).is_empty(), "the seed '%s' is refused" % wrong)
	for wrong: int in [0, 5, -1]:
		_expect(not planet.start("1", wrong).is_empty(), "the size %d is refused" % wrong)

	_expect(planet.start("18446744073709551609", 1).is_empty(), "a seed without a sign is accepted")
	_expect(planet.facts().seed == "-7", "and shown as the simulation shows it")
	for size: int in [1, 2, 3, 4]:
		await _check_size(planet, size)
	print("Failed planet checks: %d" % _failed)
	quit(1 if _failed else 0)


func _check_size(planet: Object, size: int) -> void:
	_expect(planet.start("-7", size).is_empty(), "size %d is accepted" % size)
	var facts: Dictionary = planet.facts()
	_expect(facts.size == size and facts.regions.size() == 6 * size * size, "size %d has all its regions" % size)
	for region: Dictionary in facts.regions:
		var frame: Transform3D = planet.region_frame(region.index)
		_expect(region.index == (region.face * size + region.y) * size + region.x, "the index matches the place")
		_expect(planet.region_towards(frame.origin) == region.index, "a region is found under its middle")
		_expect(frame.basis.is_conformal() and frame.basis.determinant() > 0.0, "a region's map is not mirrored")
		_expect(region.neighbours.size() == 4, "a region has four neighbours")
		for other: int in region.neighbours:
			_expect(region.index in facts.regions[other].neighbours, "neighbours know each other")

	var globe: Dictionary = await _wait_for(planet)
	_expect(globe.type == "globe" and globe.faces.size() == 6, "a globe arrives")
	for face: Dictionary in globe.faces:
		_check_points(face.points, face.normals, face.ground, globe.side, globe.indices)
		# Seen from outside, so that Godot does not hide it.
		var corner: Array = Array(globe.indices.slice(0, 3)).map(func(i: int) -> Vector3: return face.points[i])
		_expect(Plane(corner[0], corner[1], corner[2]).normal.dot(face.middle) > 0.0, "the globe faces outwards")

	_check_edges(globe)

	var last: int = facts.regions.size() - 1
	_expect(not planet.start_region(last + 1) and not planet.start_region(-1), "other regions are refused")
	planet.start_region(0)
	_expect(planet.start_region(last), "land can be asked for")
	var land: Dictionary = await _wait_for(planet)
	_expect(land.type == "region" and land.index == last, "only the land asked for last arrives")
	_expect(land.side == 64 + 2 * land.margin and land.round.size() == land.flat.size() * 3, "land has both shapes")
	_check_points(land.flat, land.normals, land.ground, land.side, land.indices)
	var site: Vector3 = land.landing_site
	_expect(Rect2(0, 0, REGION_METRES, REGION_METRES).has_point(Vector2(site.x, site.z)), "the landing site is on the map")

	# The curved shape lies on the globe, right where the region's frame says.
	var frame: Transform3D = planet.region_frame(last).translated_local(Vector3(-0.5, 0.0, -0.5) * REGION_METRES)
	_expect((frame * (land.centre as Vector3)).length() < 0.1, "the land knows the planet's centre")
	for tile: Vector2i in [Vector2i(1, 1), Vector2i(62, 1), Vector2i(32, 32), Vector2i(1, 62)]:
		var i: int = ((tile.y + land.margin) * land.side + tile.x + land.margin)
		var place := frame * Vector3(land.round[i * 3], land.round[i * 3 + 1], land.round[i * 3 + 2])
		_expect(planet.region_towards(place) == last, "tile %s lies in its region" % tile)
		var height: float = land.flat[i].y * land.relief
		_expect(absf(place.length() - facts.radius - height) < 0.1, "tile %s has its height" % tile)


## Every edge of a face has the same points as an edge of another face, so no cracks show.
func _check_edges(globe: Dictionary) -> void:
	var side: int = globe.side
	var edges: Array[PackedVector3Array] = []
	for face: Dictionary in globe.faces:
		for start_and_step: Vector2i in [Vector2i(0, 1), Vector2i(side * (side - 1), 1), Vector2i(0, side), Vector2i(side - 1, side)]:
			var edge := PackedVector3Array()
			for i in side:
				edge.append(face.points[start_and_step.x + i * start_and_step.y])
			edges.append(edge)
	for at in edges.size():
		var edge := edges[at]
		var widest := INF
		for next in edges.size():
			var other := edges[next]
			var reversed := other.duplicate()
			reversed.reverse()
			for way: PackedVector3Array in [other, reversed]:
				# The two edges that belong together at least start in the same place.
				if next != at and way[0].distance_to(edge[0]) < 1.0 and way[side - 1].distance_to(edge[side - 1]) < 1.0:
					widest = 0.0
					for i in side:
						widest = maxf(widest, way[i].distance_to(edge[i]))
		_expect(widest < 0.01, "the faces meet without cracks, not %.2f metres apart" % widest)


func _check_points(points: PackedVector3Array, normals: PackedVector3Array, ground: PackedByteArray, side: int, indices: PackedInt32Array) -> void:
	var count := side * side
	_expect(points.size() == count and normals.size() == count and ground.size() == count, "every point is complete")
	_expect(indices.size() == (side - 1) * (side - 1) * 6, "every cell is drawn")
	_expect(Array(ground).max() < 8, "every ground number is known")


func _wait_for(planet: Object) -> Dictionary:
	while true:
		var done: Dictionary = planet.poll()
		if not done.is_empty():
			return done
		await process_frame
	return {}


func _give_up() -> void:
	printerr("The planet checks did not finish.")
	quit(1)


func _expect(passed: bool, what: String) -> void:
	if not passed:
		printerr("Not true: " + what)
		_failed += 1
