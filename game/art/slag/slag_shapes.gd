class_name SlagShapes
## Builds the low-poly shapes for falling slag. Each is one mesh with one material,
## coloured at its corners, so that any number of them costs a phone little.
##
## Light and shade are painted in, because Godot draws a lit material without the sun
## for its first few frames, which made new shapes start dark.

## Towards the sun in the main scene.
const SUN := Vector3(0.35, 0.78, 0.51)
const CRATER_SIDES := 14
const CRATER_FLATNESS := 0.06
const STREAK_LENGTH := 70.0
## Slag always comes from the same side of the sky, leaning away from the camera.
const FALLS_FROM := Vector3(0.3, 1.0, -0.35)


## A broken rim around a dark floor. The rim's crest is 1 unit from the middle.
##
## It is shaded like a steep rim but is almost flat, so that landing zones drawn over it
## later stay whole. At the largest size it must stay below RegionView.ZONE_HEIGHT.
static func crater() -> ArrayMesh:
	var random := RandomNumberGenerator.new()
	random.seed = 1
	var floor_edge: Array[Vector3] = []
	var crest: Array[Vector3] = []
	var foot: Array[Vector3] = []
	for side in CRATER_SIDES:
		var out := Vector3.RIGHT.rotated(Vector3.UP, TAU * side / CRATER_SIDES)
		floor_edge.append(out * 0.72 + Vector3.UP * 0.05)
		crest.append(out * random.randf_range(0.9, 1.08) + Vector3.UP * random.randf_range(0.1, 0.24))
		foot.append(out * random.randf_range(1.2, 1.5))
	var tool := _start()
	for side in CRATER_SIDES:
		var next := (side + 1) % CRATER_SIDES
		_shaded_face(tool, [Vector3.UP * 0.05, floor_edge[side], floor_edge[next]], Palette.ASH_DARK)
		_shaded_quad(tool, floor_edge[side], crest[side], crest[next], floor_edge[next], Palette.ASH_DARK)
		_shaded_quad(tool, crest[side], foot[side], foot[next], crest[next],
				Palette.ASH_LIGHT if side % 3 else Palette.ASH)
	return _finish(tool, _painted(), CRATER_FLATNESS)


## What the slag leaves in the air behind it: widest and hottest at the ground.
static func streak(hot: Color, cooler: Color) -> ArrayMesh:
	var tool := _start()
	var top := FALLS_FROM.normalized() * STREAK_LENGTH
	for side in 5:
		var from := Vector3.RIGHT.rotated(Vector3.UP, TAU * side / 5.0)
		var to := Vector3.RIGHT.rotated(Vector3.UP, TAU * (side + 1) / 5.0)
		var middle := top * 0.3
		_quad(tool, from, middle + from * 0.6, middle + to * 0.6, to, hot)
		_face(tool, [middle + from * 0.6, top, middle + to * 0.6], cooler)
	return _finish(tool, _painted())


## A thin ring, 1 unit across its radius. It stays thin when it spreads.
static func ring(colour: Color, width := 0.03) -> ArrayMesh:
	var tool := _start()
	for side in 48:
		var from := Vector3.RIGHT.rotated(Vector3.UP, TAU * side / 48.0)
		var to := Vector3.RIGHT.rotated(Vector3.UP, TAU * (side + 1) / 48.0)
		_quad(tool, from * (1.0 - width), from, to, to * (1.0 - width), colour)
	return _finish(tool, _painted())


## The one bright pulse of an impact.
static func flash(colour: Color) -> SphereMesh:
	var ball := SphereMesh.new()
	ball.radius = 1.0
	ball.height = 2.0
	ball.radial_segments = 12
	ball.rings = 5
	var material := StandardMaterial3D.new()
	material.albedo_color = colour
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	ball.material = material
	return ball


## A solid lump of smoke.
static func puff() -> ArrayMesh:
	var tool := _start()
	_ball(tool, Vector3.ZERO, 1.0, Palette.ASH_LIGHT, Palette.ASH)
	return _finish(tool, _painted())


## The still puffs above a hot pile, one for each step of heat. They drift away from the
## side that slag falls from. Paler than other smoke, because players count them.
static func heat_puffs(heat: int) -> ArrayMesh:
	var tool := _start()
	for step in heat:
		_ball(tool, Vector3(-0.9 - 0.8 * step, 2.0 + 0.75 * step, -0.4 * step), 0.38 + 0.1 * step, Palette.HULL_LIGHT, Palette.HULL)
	return _finish(tool, _painted())


## A flying piece. Particles give it its colour.
static func chunk() -> ArrayMesh:
	var tool := _start()
	var corners: Array[Vector3] = [Vector3(1, 1, 1), Vector3(-1, -1, 1), Vector3(-1, 1, -1), Vector3(1, -1, -1)]
	for face: Array in [[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]]:
		_face(tool, [corners[face[0]] * 0.5, corners[face[1]] * 0.5, corners[face[2]] * 0.5], Color.WHITE)
	var material := _painted()
	material.cull_mode = BaseMaterial3D.CULL_DISABLED
	return _finish(tool, material)


static func _ball(tool: SurfaceTool, at: Vector3, radius: float, colour: Color, under: Color) -> void:
	const SIDES := 6
	var rows: Array[Array] = []
	for height: float in [0.6, -0.4]:
		var row: Array[Vector3] = []
		for side in SIDES:
			var out := Vector3.RIGHT.rotated(Vector3.UP, TAU * (side + height) / SIDES)
			row.append(at + (out * sqrt(1.0 - height * height) + Vector3.UP * height) * radius)
		rows.append(row)
	for side in SIDES:
		var next := (side + 1) % SIDES
		_shaded_face(tool, [at + Vector3.UP * radius, rows[0][side], rows[0][next]], colour)
		_shaded_quad(tool, rows[0][side], rows[1][side], rows[1][next], rows[0][next], colour)
		_shaded_face(tool, [at + Vector3.DOWN * radius, rows[1][next], rows[1][side]], under)


static func _painted() -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.vertex_color_use_as_albedo = true
	material.vertex_color_is_srgb = true
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	return material


static func _start() -> SurfaceTool:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	return tool


## Flattens after the shading is painted, so the shape still looks tall.
static func _finish(tool: SurfaceTool, material: Material, flatness := 1.0) -> ArrayMesh:
	var arrays := tool.commit_to_arrays()
	var corners: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
	for index in corners.size():
		corners[index].y *= flatness
	arrays[Mesh.ARRAY_VERTEX] = corners
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	mesh.surface_set_material(0, material)
	return mesh


## Corners run anticlockwise seen from outside. Godot wants them the other way round.
static func _face(tool: SurfaceTool, corners: Array[Vector3], colour: Color) -> void:
	tool.set_color(colour)
	for corner: Vector3 in [corners[0], corners[2], corners[1]]:
		tool.add_vertex(corner)


static func _quad(tool: SurfaceTool, a: Vector3, b: Vector3, c: Vector3, d: Vector3, colour: Color) -> void:
	_face(tool, [a, b, c], colour)
	_face(tool, [a, c, d], colour)


static func _shaded_face(tool: SurfaceTool, corners: Array[Vector3], colour: Color) -> void:
	var out := (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalized()
	var light := 0.65 + 0.4 * maxf(out.dot(SUN), 0.0)
	_face(tool, corners, Color(colour.r * light, colour.g * light, colour.b * light).clamp())


static func _shaded_quad(tool: SurfaceTool, a: Vector3, b: Vector3, c: Vector3, d: Vector3, colour: Color) -> void:
	_shaded_face(tool, [a, b, c], colour)
	_shaded_face(tool, [a, c, d], colour)
