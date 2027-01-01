class_name GlobeView
extends Node3D
## Draws the globe, and the land of the one region that is open or being opened.

const GLOBE_SHADER := preload("res://scenes/globe/globe.gdshader")
const LAND_SHADER := preload("res://scenes/globe/region_land.gdshader")
const REGION_METRES := 256.0
## How far around a region its surroundings show on its map, as parts of all the scenery made.
const FADE_FROM := 0.55
## The pattern of each kind of land repeats once for each region, so that it can be seen from far.
const PATTERN_METRES := 256.0
## How far the globe sinks under the open region, in metres, from high up and from close by.
const SINK_HIGH := 12.0
const SINK_LOW := 90.0
## No hill is seen from further past the horizon than this angle.
const HILL_ANGLE := 0.2
## How long the graphics driver gets to prepare the shaders, the first time a globe is shown. On a
## Pixel 11 Pro XL each took about a second. Nothing tells when the driver is done.
const PREPARE_SECONDS := 1.5
## How many frames the shaders are drawn for after that. After 1 or 3, the first zoom still had
## one slow frame on a computer without a graphics card. After 10 it had none.
const REHEARSAL_FRAMES := 10
## From one shader to the next. All in one frame froze a Pixel 11 Pro XL for half a second.
const FRAMES_BETWEEN := 3

var sky := Color.BLACK

var _size := 1
var _radius := 1.0
var _faces: Array[MeshInstance3D] = []
var _face_materials: Array[ShaderMaterial] = []
## Directions spread over each face, for finding out whether any of it is in view.
var _face_directions: Array[PackedVector3Array] = []
var _land := MeshInstance3D.new()
var _land_material: ShaderMaterial
## Hidden triangles with the globe's and the land's shader. See `_prepare_shaders`.
var _rehearsals: Array[MeshInstance3D] = []
var _landing_mark := MeshInstance3D.new()
var _frame := Transform3D.IDENTITY

## Becomes 0 after the first wait in a game. Without a graphics card there is nothing to prepare.
static var _seconds_to_prepare := PREPARE_SECONDS if RenderingServer.get_rendering_device() != null else 0.0


func _ready() -> void:
	_land.hide()
	add_child(_land)
	_landing_mark.hide()
	add_child(_landing_mark)
	_prepare_shaders()


func _make_landing_mark() -> void:
	var pin := CylinderMesh.new()
	pin.bottom_radius = 0.0
	pin.top_radius = 0.03
	pin.height = 0.1
	pin.radial_segments = 4
	pin.rings = 0
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.albedo_color = Palette.LAMP
	pin.material = material
	_landing_mark.mesh = pin


func clear() -> void:
	drop_land()
	_landing_mark.hide()
	for face in _faces:
		face.queue_free()
	_faces.clear()
	_face_materials.clear()
	_face_directions.clear()


## Draws a globe from PlanetLink, after `clear`. A region may be open already. `landing_frame` is where the first landing region lies.
func show_globe(globe: Dictionary, facts: Dictionary, landing_frame: Transform3D) -> void:
	_size = facts.size
	_radius = facts.radius
	for face: Dictionary in globe.faces:
		var material := _make_material(GLOBE_SHADER, face.ground, globe.side)
		material.set_shader_parameter("tile_metres", globe.cell_metres)
		material.set_shader_parameter("map_start", Vector2.ONE * -globe.cell_metres / 2.0)
		material.set_shader_parameter("pattern_metres", PATTERN_METRES)
		material.set_shader_parameter("regions", float(_size))
		material.set_shader_parameter("chosen_colour", Palette.HULL_LIGHT)
		_face_materials.append(material)

		var drawn := MeshInstance3D.new()
		drawn.mesh = _face_mesh(face, globe.indices)
		drawn.material_override = material
		add_child(drawn)
		_faces.append(drawn)

		var directions := PackedVector3Array()
		var side: int = globe.side
		var step := (side - 1) / 8
		for y in range(0, side, step):
			for x in range(0, side, step):
				directions.append(face.points[y * side + x].normalized())
		_face_directions.append(directions)
	# Above the hills. Its size is in parts of the planet's radius.
	_landing_mark.transform = landing_frame.translated_local(Vector3.UP * _radius * 0.1)
	_landing_mark.show()


## Outlines one region of PlanetLink's facts, or none if it is empty.
func choose(region: Dictionary) -> void:
	for face in _face_materials.size():
		var here: bool = region.get("face", -1) == face
		_face_materials[face].set_shader_parameter("chosen", Vector2(region.x, region.y) if here else -Vector2.ONE)


## Where the open region's middle is. The globe sinks around it.
func focus(frame: Transform3D) -> void:
	_frame = frame


## Returns once the globe can be drawn without freezing the game.
func wait_until_prepared() -> void:
	if _seconds_to_prepare > 0.0:
		await get_tree().create_timer(_seconds_to_prepare).timeout
		while _landing_mark.mesh == null:
			await get_tree().process_frame
		_seconds_to_prepare = 0.0
		# Some drivers only finish when something is drawn. That takes time too.
		for rehearsal in _rehearsals:
			rehearsal.visible = not has_land()
			await _wait_between()
	# The first zoom must not wait for them.
	_show_rehearsals(not has_land())
	_hide_rehearsals_soon()


## A Pixel 11 Pro XL ran at 30 frames a second for as long as these triangles were drawn.
func _hide_rehearsals_soon() -> void:
	var tree := get_tree()
	for frame in REHEARSAL_FRAMES:
		await tree.process_frame
	_show_rehearsals(false)


func _show_rehearsals(shown: bool) -> void:
	for rehearsal in _rehearsals:
		rehearsal.visible = shown


## Preparing a shader takes a phone about a second. The game freezes for that long if something
## with a new shader comes into view, but not if it is hidden: then Godot prepares it in the
## background. These triangles have no size, and must be made of the same things as the real ones.
## Part of the work still holds up a frame, so the first time only one shader is prepared at once.
func _prepare_shaders() -> void:
	var is_first := _seconds_to_prepare > 0.0
	var nowhere := PackedVector3Array([Vector3.ZERO, Vector3.ZERO, Vector3.ZERO])
	var up := PackedVector3Array([Vector3.UP, Vector3.UP, Vector3.UP])
	var corners := PackedInt32Array([0, 1, 2])
	var face := {"points": nowhere, "normals": up, "places": PackedVector2Array([Vector2.ZERO, Vector2.ZERO, Vector2.ZERO])}
	var land := {"flat": nowhere, "normals": up, "round": PackedFloat32Array([0, 0, 0, 0, 0, 0, 0, 0, 0]), "indices": corners}
	if is_first:
		await _wait_between()
	_rehearse(_face_mesh(face, corners), GLOBE_SHADER)
	if is_first:
		await _wait_between()
	_rehearse(_land_mesh(land), LAND_SHADER)
	if is_first:
		await _wait_between()
	_make_landing_mark()


func _wait_between() -> void:
	var tree := get_tree()
	for frame in FRAMES_BETWEEN:
		await tree.process_frame


func _rehearse(mesh: ArrayMesh, shader: Shader) -> void:
	var rehearsal := MeshInstance3D.new()
	rehearsal.mesh = mesh
	rehearsal.material_override = _make_material(shader, PackedByteArray([0]), 1)
	rehearsal.extra_cull_margin = 16384.0  # Always in view.
	rehearsal.hide()
	add_child(rehearsal)
	_rehearsals.append(rehearsal)


## Draws a region's land from PlanetLink, unseen until `shape` lets it appear.
func show_land(land: Dictionary) -> void:
	_show_rehearsals(false)
	_land_material = _make_material(LAND_SHADER, land.ground, land.side)
	var margin: float = land.margin * land.tile_metres
	_land_material.set_shader_parameter("map_start", Vector2.ONE * -margin)
	_land_material.set_shader_parameter("coarse_metres", PATTERN_METRES)
	_land_material.set_shader_parameter("centre", land.centre)
	_land_material.set_shader_parameter("relief", land.relief)
	var reach := REGION_METRES / 2.0 + margin
	_land_material.set_shader_parameter("fade", Vector2(maxf(reach * FADE_FROM, REGION_METRES * 0.53), reach))
	_land.mesh = _land_mesh(land)
	_land.material_override = _land_material
	_land.transform = _frame.translated_local(Vector3(-0.5, 0.0, -0.5) * REGION_METRES)
	_land.show()


func _face_mesh(face: Dictionary, indices: PackedInt32Array) -> ArrayMesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = face.points
	arrays[Mesh.ARRAY_NORMAL] = face.normals
	arrays[Mesh.ARRAY_TEX_UV] = face.places
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


func _land_mesh(land: Dictionary) -> ArrayMesh:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = land.flat
	arrays[Mesh.ARRAY_NORMAL] = land.normals
	arrays[Mesh.ARRAY_CUSTOM0] = land.round
	arrays[Mesh.ARRAY_INDEX] = land.indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {},
		Mesh.ARRAY_CUSTOM_RGB_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
	# The curved shape lies outside the flat shape's box, and Godot would hide it.
	mesh.custom_aabb = AABB(Vector3(-700.0, -900.0, -700.0), Vector3(1656.0, 1500.0, 1656.0))
	return mesh


func drop_land() -> void:
	_land.hide()
	_land.mesh = null
	_land_material = null


func has_land() -> bool:
	return _land.mesh != null


## Shapes everything for one moment of the zoom, which runs from 0 on the globe to 1 on the
## region's map. `appear` is how much of the region's land shows. `eye` is the camera's place
## seen from the planet's centre.
func shape(zoom: float, appear: float, eye: Vector3) -> void:
	var eased := smoothstep(0.0, 1.0, zoom)
	if _land_material != null:
		_land_material.set_shader_parameter("flatten", smoothstep(0.45, 0.95, zoom))
		_land_material.set_shader_parameter("appear", appear)
		# The globe's large patterns stay until the region nearly fills the screen.
		_land_material.set_shader_parameter("coarse", 1.0 - smoothstep(0.55, 0.85, zoom))
	var region_angle := PI / 2.0 / _size
	for material in _face_materials:
		material.set_shader_parameter("focus", _frame.basis.y)
		material.set_shader_parameter("sink_inner", region_angle * (0.5 if _size == 1 else 0.7))
		material.set_shader_parameter("sink_outer", region_angle * [0.7, 0.95, 1.4, 1.4][_size - 1])
		material.set_shader_parameter("sink_metres", appear * lerpf(SINK_HIGH, SINK_LOW, eased))
		material.set_shader_parameter("haze", smoothstep(0.6, 0.95, zoom))
	_landing_mark.scale = Vector3.ONE * _radius * maxf(1.0 - zoom * 3.0, 0.001)

	var horizon := acos(clampf(_radius / maxf(eye.length(), _radius), 0.0, 1.0)) + HILL_ANGLE
	var least := cos(minf(horizon, PI))
	var towards := eye.normalized()
	for face in _faces.size():
		_faces[face].visible = zoom < 1.0 and Array(_face_directions[face]).any(
			func(direction: Vector3) -> bool: return direction.dot(towards) >= least)


func _make_material(shader: Shader, ground: PackedByteArray, side: int) -> ShaderMaterial:
	var material := LandMaterial.new(ground, side)
	material.shader = shader
	material.set_shader_parameter("region_metres", REGION_METRES)
	material.set_shader_parameter("border_colour", Palette.HULL)
	material.set_shader_parameter("sky", sky)
	return material
