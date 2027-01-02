class_name ShaderRehearsal
extends SubViewport
## Lets the graphics driver prepare the map's shaders while the menu shows. A phone takes most of a
## second for each one that the sun lights, and the game freezes for that long if something with a
## new shader comes into view. If it is hidden, Godot does most of that work in the background. The
## rest still holds up a frame, so only one thing is prepared at a time.
##
## Main adds this. It frees itself once a map has been drawn, and the prepared shaders stay.

const FRAMES_IN_USE := 10
## From one thing to the next, so that the menu keeps moving.
const FRAMES_BETWEEN := 3
## The first frames belong to the menu.
const FRAMES_BEFORE := 10
const MODEL := "res://art/surface/model.tres"
const FLAT_GROUND := "res://scenes/region/ground.gdshader"
const HEALTH_BAR := "res://scenes/waves/health_bar.gdshader"
const ZONE := "res://scenes/region/zone.gdshader"
const UNSEEN_GROUND := "res://scenes/scouting/unseen_ground.gdshader"
const ZONE_BEHIND_HILLS := "res://scenes/region/land/zone_behind.gdshader"

## What each point of a mesh holds.
const PLACE := 1 << Mesh.ARRAY_VERTEX
const NORMAL := 1 << Mesh.ARRAY_NORMAL
const TANGENT := 1 << Mesh.ARRAY_TANGENT
const COLOUR := 1 << Mesh.ARRAY_COLOR
const UV := 1 << Mesh.ARRAY_TEX_UV
const UV2 := 1 << Mesh.ARRAY_TEX_UV2
const INDEX := 1 << Mesh.ARRAY_INDEX
## What Godot's own shapes hold, such as BoxMesh.
const SHAPE := PLACE | NORMAL | TANGENT | UV | INDEX
## Godot packs some of the models more tightly as it imports them, and those count as another kind.
const PACKED := Mesh.ARRAY_FLAG_COMPRESS_ATTRIBUTES

var _frames := 0
var _frames_to_wait := FRAMES_BEFORE
## Each makes one hidden thing. Making it is part of the work, so that waits too.
var _waiting: Array[Callable] = []


func _ready() -> void:
	# Godot looks at hidden things only when it draws a 3D world. The menu has none, so this
	# draws an empty one, once for each thing.
	size = Vector2i(2, 2)
	own_world_3d = true
	msaa_3d = get_tree().root.msaa_3d
	render_target_update_mode = UPDATE_DISABLED
	add_child(Camera3D.new())

	# What the sun lights takes longest, so it comes first.
	if Looks.land:
		_rehearse(PLACE | NORMAL | TANGENT | INDEX, func() -> Material: return LandMaterial.new(PackedByteArray([0]), 1))
	else:
		_rehearse(SHAPE, _with_shader.bind(FLAT_GROUND))
	if Looks.models:
		_rehearse(SHAPE | COLOUR | UV2, func() -> Material: return load(MODEL))
		_rehearse(SHAPE | COLOUR | UV2 | PACKED, func() -> Material: return load(MODEL))
	# Not StandardMaterial3D.new by itself: an exported game refuses the whole script for it.
	_rehearse(SHAPE, func() -> Material: return StandardMaterial3D.new())

	_rehearse(SHAPE, _unlit)
	_rehearse(SHAPE, _unlit.bind({transparency = BaseMaterial3D.TRANSPARENCY_ALPHA}))
	_rehearse(SHAPE, _with_shader.bind(HEALTH_BAR))
	# The arrows on the way of a wave.
	_rehearse(PLACE | COLOUR, _unlit.bind({vertex_color_use_as_albedo = true, vertex_color_is_srgb = true,
			cull_mode = BaseMaterial3D.CULL_DISABLED}))
	# It covers the ground, so its mesh holds what the ground's does.
	_rehearse(PLACE | NORMAL | TANGENT | INDEX if Looks.land else SHAPE, _with_shader.bind(UNSEEN_GROUND))
	if Looks.land:
		for path: String in [ZONE, ZONE_BEHIND_HILLS, LandMarking.SHADER.resource_path]:
			_rehearse(PLACE | UV | INDEX, _with_shader.bind(path))
		_rehearse(PLACE | UV, _with_shader.bind(LandPath.SHADER.resource_path), Mesh.PRIMITIVE_TRIANGLE_STRIP)
	else:
		_rehearse(SHAPE, _with_shader.bind(ZONE))
	if AccessibilitySection._has_rough_zones():
		if Looks.land:
			for shader: Shader in [RoughArea.SHADER, RoughArea.HIDDEN_SHADER]:
				_rehearse(PLACE | UV | INDEX, _with_shader.bind(shader.resource_path))
		else:
			_rehearse(SHAPE, _with_shader.bind(RoughArea.SHADER.resource_path))
	if Looks.models:
		_rehearse(PLACE | COLOUR, _unlit.bind({vertex_color_use_as_albedo = true, vertex_color_is_srgb = true}))
	_waiting.append(_make_word)
	_waiting.append(_make_badge)


func _process(_seconds: float) -> void:
	if get_tree().root.get_camera_3d() == null:
		_prepare_next()
		return
	_frames += 1
	if _frames > FRAMES_IN_USE:
		queue_free()


func _prepare_next() -> void:
	_frames_to_wait -= 1
	if _waiting.is_empty() or _frames_to_wait > 0:
		return
	_frames_to_wait = FRAMES_BETWEEN
	var part: GeometryInstance3D = _waiting.pop_front().call()
	part.hide()
	add_child(part)
	render_target_update_mode = UPDATE_ONCE


func _with_shader(path: String) -> ShaderMaterial:
	var material := ShaderMaterial.new()
	material.shader = load(path)
	return material


func _unlit(settings := {}) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	for setting: String in settings:
		material.set(setting, settings[setting])
	return material


func _make_word() -> GeometryInstance3D:
	var word := Label3D.new()
	word.text = "1"
	return _at_any_distance(word)


func _make_badge() -> GeometryInstance3D:
	var badge := Sprite3D.new()
	badge.texture = PlaceholderTexture2D.new()
	return _at_any_distance(badge)


## Words and crew badges face the camera and keep their size.
func _at_any_distance(part: GeometryInstance3D) -> GeometryInstance3D:
	part.set("billboard", BaseMaterial3D.BILLBOARD_ENABLED)
	part.set("no_depth_test", true)
	part.set("fixed_size", true)
	return part


## `holds` must name the same things as the real mesh, or the real one needs other preparations.
func _rehearse(holds: int, make_material: Callable, kind := Mesh.PRIMITIVE_TRIANGLES) -> void:
	_waiting.append(_make_part.bind(holds, make_material, kind))


func _make_part(holds: int, make_material: Callable, kind: Mesh.PrimitiveType) -> GeometryInstance3D:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3.ZERO, Vector3.ZERO, Vector3.ZERO])
	if holds & NORMAL:
		arrays[Mesh.ARRAY_NORMAL] = PackedVector3Array([Vector3.UP, Vector3.UP, Vector3.UP])
	if holds & TANGENT:
		arrays[Mesh.ARRAY_TANGENT] = PackedFloat32Array([1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1])
	if holds & COLOUR:
		arrays[Mesh.ARRAY_COLOR] = PackedColorArray([Color.WHITE, Color.WHITE, Color.WHITE])
	if holds & UV:
		arrays[Mesh.ARRAY_TEX_UV] = PackedVector2Array([Vector2.ZERO, Vector2.ZERO, Vector2.ZERO])
	if holds & UV2:
		arrays[Mesh.ARRAY_TEX_UV2] = PackedVector2Array([Vector2.ZERO, Vector2.ZERO, Vector2.ZERO])
	if holds & INDEX:
		arrays[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2])
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(kind, arrays, [], {}, holds & PACKED)
	var part := MeshInstance3D.new()
	part.mesh = mesh
	part.material_override = make_material.call()
	return part
