extends Node3D
## Prototype: a planet from one seed, and a zoom from its globe into matching local maps.
##
## One metre is one unit on both screens, so the zoom is only a camera move while the land
## under it unbends. The end of the zoom copies the angle and distances of the game's map camera.

enum Mode { GLOBE, ZOOMING, REGION }

const SKY := Color("#1f252b")
const REGION_PITCH := deg_to_rad(-55.0)
const START_DISTANCE := 230.0
const MIN_DISTANCE := 40.0
const MAX_DISTANCE := 360.0
const ZOOM_SECONDS := 1.8
const TAP_SLOP := 12.0
const MOUSE := -1
## Cells along each cube face of the globe's mesh.
const GLOBE_CELLS := 128
const SIZES: Dictionary[String, int] = {"Tiny": 1, "Small": 2, "Medium": 4, "Large": 8}

var link := PlanetLink.new()
var mode := Mode.GLOBE
var planet_seed := 1
var size := 4

var _camera := Camera3D.new()
var _globe := MeshInstance3D.new()
var _patch := MeshInstance3D.new()
var _globe_material := ShaderMaterial.new()
var _patch_material := ShaderMaterial.new()
var _title := Label.new()
var _stats := Label.new()
var _result := Label.new()
var _back := Button.new()

var _longitude := 0.5
var _latitude := 0.35
var _altitude := 1000.0
var _region := Vector3i.ZERO
var _frame := Transform3D.IDENTITY
var _target := Vector3.ZERO
var _distance := START_DISTANCE
## 0 on the globe, 1 on the local map.
var _zoom := 0.0
var _zoom_to := 0.0
var _patch_ready := false
var _appear := 0.0
var _ground_height := 0.0

var _pointers: Dictionary[int, Vector2] = {}
var _press_at := Vector2.ZERO
var _can_tap := false

var _globe_ms := 0.0
var _region_ms := 0.0
var _upload_ms := 0.0
var _opened_at := 0
var _wait_ms := 0.0
var _frames: PackedFloat32Array = []
var _testing := false


func _ready() -> void:
	var environment := Environment.new()
	environment.background_mode = Environment.BG_COLOR
	environment.background_color = SKY.darkened(0.45)
	environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	environment.ambient_light_color = Color("#b8c4d0")
	environment.ambient_light_energy = 0.55
	var world := WorldEnvironment.new()
	world.environment = environment
	add_child(world)
	_camera.far = 20000.0
	add_child(_camera)
	# The sun rides with the camera, so the side in view is always lit.
	var sun := DirectionalLight3D.new()
	sun.rotation = Vector3(deg_to_rad(-20.0), deg_to_rad(-48.0), 0.0)
	sun.light_energy = 1.15
	_camera.add_child(sun)
	_globe_material.shader = preload("res://globe.gdshader")
	_patch_material.shader = preload("res://patch.gdshader")
	for material: ShaderMaterial in [_globe_material, _patch_material]:
		material.set_shader_parameter("sky", environment.background_color)
	_globe.material_override = _globe_material
	_patch.material_override = _patch_material
	add_child(_globe)
	add_child(_patch)
	_build_screen()
	new_planet(planet_seed, size)

	var arguments := OS.get_cmdline_user_args()
	if "--shots" in arguments:
		_take_shots()
	elif "--test" in arguments or OS.has_feature("autotest"):
		await get_tree().create_timer(2.0).timeout
		speed_test()


func new_planet(new_seed: int, new_size: int) -> void:
	planet_seed = new_seed
	size = new_size
	mode = Mode.GLOBE
	_zoom = 0.0
	_zoom_to = 0.0
	_drop_patch()
	link.start_planet(planet_seed, size, GLOBE_CELLS)
	# A tiny planet is no wider than a region's map, so start far enough out to still zoom in.
	_altitude = link.radius() * (1.05 if size > 1 else float(_argument("--altitude=", "1.8")))
	_title.text = "Planet %d, making it…" % planet_seed


func open_region(at: Vector3i) -> void:
	_region = at
	_frame = link.region_frame(at)
	_target = Vector3.ZERO
	_distance = START_DISTANCE
	_ground_height = 0.0
	_patch_ready = false
	_appear = 0.0
	_opened_at = Time.get_ticks_usec()
	_wait_ms = 0.0
	link.start_region(at)
	_title.text = link.region_name(at)
	mode = Mode.ZOOMING
	_zoom_to = 1.0


func leave_region() -> void:
	if mode == Mode.GLOBE:
		return
	# Come back above the region, not above wherever the globe was before.
	var up := _frame.basis.y
	_latitude = clampf(asin(clampf(up.y, -1.0, 1.0)), -1.4, 1.4)
	_longitude = atan2(up.x, up.z)
	mode = Mode.ZOOMING
	_zoom_to = 0.0


func _process(delta: float) -> void:
	if _testing:
		_frames.append(delta * 1000.0)
	_take_finished_work()
	if mode == Mode.ZOOMING:
		_move_zoom(delta)
	if _patch_ready:
		_appear = minf(_appear + delta * 5.0, 1.0)
	_place_camera()
	_back.visible = mode != Mode.GLOBE
	_stats.text = "%d fps   globe %.0f ms   region %.0f ms   to screen %.1f ms   waited %.0f ms\n%s   %.0f MB   %s" % [
		Engine.get_frames_per_second(), _globe_ms, _region_ms, _upload_ms, _wait_ms,
		RenderingServer.get_video_adapter_name(),
		(OS.get_static_memory_usage() + Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED)) / 1048576.0,
		OS.get_name(),
	]


func _move_zoom(delta: float) -> void:
	# The camera sets off at once. It only waits, high up, if the land is not ready.
	var limit := 1.0 if _patch_ready or _zoom_to == 0.0 else 0.4
	var next := move_toward(_zoom, _zoom_to, delta / ZOOM_SECONDS)
	if next > limit:
		next = maxf(limit, _zoom)
		_wait_ms += delta * 1000.0
	_zoom = next
	if _zoom == _zoom_to:
		mode = Mode.REGION if _zoom == 1.0 else Mode.GLOBE
		if mode == Mode.GLOBE:
			_drop_patch()
			_title.text = _planet_name()


func _globe_frame() -> Transform3D:
	var turn := Basis(Vector3.UP, _longitude) * Basis(Vector3.RIGHT, -_latitude)
	# The point under the camera: up is outwards and back is south.
	var basis_out := Basis(turn.x, turn.z, -turn.y)
	return Transform3D(basis_out, basis_out.y * link.radius())


func _place_camera() -> void:
	var t := smoothstep(0.0, 1.0, _zoom)
	var from := _globe_frame()
	var turn := from.basis.get_rotation_quaternion().slerp(_frame.basis.get_rotation_quaternion(), smoothstep(0.0, 0.6, _zoom))
	var ground := Transform3D(Basis(turn), Basis(turn).y * link.radius())
	var pitch := lerpf(-PI / 2.0, REGION_PITCH, smoothstep(0.35, 1.0, _zoom))
	var distance := exp(lerpf(log(_altitude), log(_distance), t))
	var look := Basis(Vector3.RIGHT, pitch)
	var target := (_target + Vector3.UP * _ground_height) * t
	_camera.global_transform = ground * Transform3D(look, target + look.z * distance)
	_camera.near = maxf(distance * 0.02, 1.0)

	_patch.transform = _frame
	_patch_material.set_shader_parameter("flatten", smoothstep(0.45, 0.95, _zoom))
	_patch_material.set_shader_parameter("appear", _appear)
	# One region spans a quarter turn divided by the planet's size.
	var region_angle := PI / 2.0 / size
	_globe_material.set_shader_parameter("focus", _frame.basis.y)
	_globe_material.set_shader_parameter("hole_inner", region_angle * (0.7 if size > 1 else 0.5))
	_globe_material.set_shader_parameter("hole_outer", region_angle * [0.7, 0.95, 1.4][mini(size, 3) - 1])
	_globe_material.set_shader_parameter("sink", _appear * lerpf(12.0, 90.0, t) if _patch_ready else 0.0)
	_globe_material.set_shader_parameter("haze", smoothstep(0.6, 0.95, _zoom))


func _take_finished_work() -> void:
	var done: Dictionary = link.poll()
	if done.is_empty():
		return
	var start := Time.get_ticks_usec()
	if done.has("globe"):
		var mesh := ArrayMesh.new()
		for face: Dictionary in done.globe:
			var arrays := []
			arrays.resize(Mesh.ARRAY_MAX)
			arrays[Mesh.ARRAY_VERTEX] = face.points
			arrays[Mesh.ARRAY_COLOR] = face.colours
			arrays[Mesh.ARRAY_TEX_UV] = face.places
			arrays[Mesh.ARRAY_INDEX] = _grid_indices(GLOBE_CELLS + 1)
			mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		_globe.mesh = mesh
		_globe_ms = done.ms
		print("GLOBE_STEP globe on screen after %d ms" % Time.get_ticks_msec())
		_title.text = _planet_name()
	else:
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = done.flat
		arrays[Mesh.ARRAY_CUSTOM0] = done.round
		arrays[Mesh.ARRAY_COLOR] = done.colours
		arrays[Mesh.ARRAY_INDEX] = _grid_indices(done.side)
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {},
			Mesh.ARRAY_CUSTOM_RGB_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
		# The curved shape lies outside the flat shape's box.
		mesh.custom_aabb = AABB(Vector3.ONE * -600.0, Vector3.ONE * 1200.0)
		var reach: float = (done.side - 1) * 2.0
		_patch_material.set_shader_parameter("fade", Vector2(maxf(reach * 0.55, 150.0 if size > 1 else 135.0), reach))
		_patch.mesh = mesh
		_patch.show()
		_patch_ready = true
		_ground_height = done.pad.y
		_region_ms = done.ms
		print("GLOBE_STEP region ready after %d ms" % Time.get_ticks_msec())
	_upload_ms = (Time.get_ticks_usec() - start) / 1000.0


var _index_cache: Dictionary[int, PackedInt32Array] = {}


func _grid_indices(side: int) -> PackedInt32Array:
	if side in _index_cache:
		return _index_cache[side]
	var out := PackedInt32Array()
	out.resize((side - 1) * (side - 1) * 6)
	var at := 0
	for y in side - 1:
		for x in side - 1:
			var i := y * side + x
			for corner: int in [i, i + 1, i + side, i + 1, i + side + 1, i + side]:
				out[at] = corner
				at += 1
	_index_cache[side] = out
	return out


func _drop_patch() -> void:
	_patch.hide()
	_patch.mesh = null
	_patch_ready = false
	_appear = 0.0


func _planet_name() -> String:
	return "Planet %d, %d regions. Tap a region to land." % [planet_seed, 6 * size * size]


# Input: drag to turn or pan, pinch or wheel to zoom, tap to land.

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouse and event.device == InputEvent.DEVICE_ID_EMULATION:
		return
	if event is InputEventScreenTouch:
		_touch(event.index, event.position, event.pressed)
	elif event is InputEventScreenDrag:
		_drag(event.index, event.position)
	elif event is InputEventMouseMotion:
		_drag(MOUSE, event.position)
	elif event is InputEventMouseButton:
		if event.button_index == MOUSE_BUTTON_LEFT:
			_touch(MOUSE, event.position, event.pressed)
		elif event.pressed and event.button_index == MOUSE_BUTTON_WHEEL_UP:
			_zoom_by(0.88)
		elif event.pressed and event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
			_zoom_by(1.0 / 0.88)


func _touch(index: int, at: Vector2, pressed: bool) -> void:
	if pressed:
		_can_tap = _pointers.is_empty()
		_press_at = at
		_pointers[index] = at
	elif _pointers.erase(index) and _can_tap and mode == Mode.GLOBE:
		var hit: Variant = _globe_point(at)
		if hit != null:
			open_region(link.region_at((hit as Vector3).normalized()))


func _drag(index: int, to: Vector2) -> void:
	if index not in _pointers:
		return
	if _can_tap and to.distance_to(_press_at) < TAP_SLOP:
		return
	_can_tap = false
	var before := _pointers.values()
	_pointers[index] = to
	var after := _pointers.values()
	if before.size() >= 2:
		_zoom_by(maxf(before[0].distance_to(before[1]), 1.0) / maxf(after[0].distance_to(after[1]), 1.0))
		return
	var move: Vector2 = after[0] - before[0]
	var metres := 2.0 * tan(deg_to_rad(_camera.fov / 2.0)) / get_viewport().get_visible_rect().size.y
	if mode == Mode.GLOBE:
		var turn := metres * _altitude / link.radius()
		_longitude -= move.x * turn / maxf(cos(_latitude), 0.3)
		_latitude = clampf(_latitude + move.y * turn, -1.4, 1.4)
	elif mode == Mode.REGION:
		_target.x = clampf(_target.x - move.x * metres * _distance, -128.0, 128.0)
		_target.z = clampf(_target.z - move.y * metres * _distance / sin(-REGION_PITCH), -128.0, 128.0)


func _zoom_by(factor: float) -> void:
	if mode == Mode.GLOBE:
		_altitude *= factor
		var radius := link.radius()
		if _altitude < radius * 0.4 and factor < 1.0:
			_altitude = radius * 0.6
			open_region(link.region_at(_globe_frame().basis.y))
		_altitude = clampf(_altitude, radius * 0.4, radius * 2.5)
	elif mode == Mode.REGION:
		if _distance * factor > MAX_DISTANCE * 1.05:
			leave_region()
		_distance = clampf(_distance * factor, MIN_DISTANCE, MAX_DISTANCE)


func _globe_point(screen: Vector2) -> Variant:
	var hits := Geometry3D.segment_intersects_sphere(
		_camera.project_ray_origin(screen),
		_camera.project_ray_origin(screen) + _camera.project_ray_normal(screen) * 20000.0,
		Vector3.ZERO, link.radius())
	return hits[0] if hits.size() > 0 else null


func _build_screen() -> void:
	var layer := CanvasLayer.new()
	add_child(layer)
	var margin := MarginContainer.new()
	margin.set_anchors_preset(Control.PRESET_FULL_RECT)
	margin.mouse_filter = Control.MOUSE_FILTER_IGNORE
	for side: String in ["left", "right", "top", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 28)
	layer.add_child(margin)
	var column := VBoxContainer.new()
	column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	margin.add_child(column)
	_title.add_theme_font_size_override("font_size", 28)
	_stats.add_theme_font_size_override("font_size", 16)
	_result.add_theme_font_size_override("font_size", 20)
	for label: Label in [_title, _stats, _result]:
		label.add_theme_constant_override("outline_size", 6)
		label.add_theme_color_override("font_outline_color", SKY.darkened(0.6))
		column.add_child(label)
	var space := Control.new()
	space.size_flags_vertical = Control.SIZE_EXPAND_FILL
	space.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_child(space)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 12)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	column.add_child(row)
	_add_button(row, _back, "Back to the planet", leave_region)
	for title: String in SIZES:
		_add_button(row, Button.new(), title, func() -> void: new_planet(planet_seed, SIZES[title]))
	_add_button(row, Button.new(), "New planet", func() -> void: new_planet(randi() % 100000, size))
	_add_button(row, Button.new(), "Speed test", speed_test)


func _add_button(row: Container, button: Button, title: String, action: Callable) -> void:
	button.text = title
	button.custom_minimum_size = Vector2(0, 56)
	button.add_theme_font_size_override("font_size", 20)
	button.pressed.connect(action)
	row.add_child(button)


## Turns the globe, then zooms into five regions and back, and shows how smooth it was.
func speed_test() -> void:
	if _testing:
		return
	var results: PackedStringArray = []
	_result.text = "Speed test running. Please don't touch the screen."
	for test_size: int in [4, 8]:
		new_planet(1, test_size)
		while _globe.mesh == null or _title.text.ends_with("…"):
			await get_tree().process_frame
		await get_tree().create_timer(0.5).timeout
		var region_ms := link.time_region_ms()
		await get_tree().process_frame
		await get_tree().process_frame
		_frames.clear()
		_testing = true
		var longest_wait := 0.0
		var slowest_land := 0.0
		for i in 5:
			var last := test_size - 1
			open_region(Vector3i(i * 3 % test_size, last - i % test_size, i))
			while mode != Mode.REGION:
				await get_tree().process_frame
			longest_wait = maxf(longest_wait, _wait_ms)
			slowest_land = maxf(slowest_land, _region_ms)
			# Timed, not counted in frames, so a slow device still finishes.
			var pan_until := Time.get_ticks_msec() + 700
			while Time.get_ticks_msec() < pan_until:
				_target.x = minf(_target.x + 2.0, 100.0)
				await get_tree().process_frame
			leave_region()
			while mode != Mode.GLOBE:
				await get_tree().process_frame
		_testing = false
		print("GLOBE_STEP finished %d regions after %d ms" % [6 * test_size * test_size, Time.get_ticks_msec()])
		var times := Array(_frames)
		times.sort()
		var total := 0.0
		for time: float in times:
			total += time
		results.append("%d regions: %.0f fps, slow frames %.0f ms, worst %.0f ms, bare region %.1f ms, zoom land %.0f ms, longest wait %.0f ms, globe %.0f ms" % [
			6 * test_size * test_size, 1000.0 * times.size() / total, times[int(times.size() * 0.99)], times[-1],
			region_ms, slowest_land, longest_wait, _globe_ms])
	_result.text = "Speed test done. A screenshot of this is all I need.\n" + "\n".join(results)
	print("GLOBE_RESULT ", RenderingServer.get_video_adapter_name(), " | ", " | ".join(results))
	if "--test" in OS.get_cmdline_user_args():
		get_tree().quit()


## Saves pictures of the zoom at fixed moments, for checking it without a person.
func _take_shots() -> void:
	set_process(false)
	var arguments := OS.get_cmdline_user_args()
	var folder := arguments[arguments.find("--shots") + 1]
	var region := Vector3i(1, 2, 0)
	for argument in arguments:
		if argument.begins_with("--region="):
			var parts := argument.trim_prefix("--region=").split(",")
			region = Vector3i(int(parts[0]), int(parts[1]), int(parts[2]))
		if argument.begins_with("--planet="):
			var parts := argument.trim_prefix("--planet=").split(",")
			new_planet(int(parts[0]), int(parts[1]))
	while _globe.mesh == null:
		_take_finished_work()
		await get_tree().process_frame
	open_region(region)
	_latitude = asin(_frame.basis.y.y) * 0.6
	_longitude = atan2(_frame.basis.y.x, _frame.basis.y.z) - 0.35
	while not _patch_ready:
		_take_finished_work()
		await get_tree().process_frame
	var steps: Array = range(0, 101, 4) if "--every" in arguments else [0, 35, 50, 65, 80, 100]
	for step: int in steps:
		_zoom = step / 100.0
		_appear = 0.0 if step == 0 else 1.0
		_back.visible = step > 0
		_place_camera()
		for i in 3:
			await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png("%s/zoom_%03d.png" % [folder, step])
	get_tree().quit()


func _argument(start: String, otherwise: String) -> String:
	for argument in OS.get_cmdline_user_args():
		if argument.begins_with(start):
			return argument.trim_prefix(start)
	return otherwise
