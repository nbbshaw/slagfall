extends Node
## Times the real planet and the screens on this device, by itself. For one test build only: this
## branch is never merged. Every result is a line in Godot's log that starts with TIMING.

const SEED := "1"
const RUN_SEED := 1
const WARM_UP_SECONDS := 3.0

## Shorter waits, to try the script itself: pass `-- quick`.
var _quick := "quick" in OS.get_cmdline_user_args()
var _still := 1.0 if _quick else 15.0
var _memory_wait := 0.5 if _quick else 10.0

const OLD := "res://art/timing_old/"
const NEW := {
	"drill": "res://art/buildings/drill.glb", "beacon": "res://art/defences/beacon.glb",
	"truck": "res://art/vehicles/truck.glb",
}
## Metres from the middle of the first view to the glowing piles.
const GLOWS_AT := Vector3(19.5, 0.0, 14.0)
var _old_colours: Array = [
	[Palette.DUST * 0.8, Palette.DUST], [Palette.ASH_DARK, Palette.ASH], [Palette.ASH_DARK, Palette.ASH],
	[Palette.ASH_DARK * 0.8, Palette.ASH_LIGHT], [Palette.ASH_DARK, Palette.SLAG_DULL * 0.6],
	[Palette.ASH_DARK, Palette.HULL_DARK], [Palette.ASH * 0.85, Palette.HULL * 0.7],
	[Palette.ASH_DARK, Palette.HULL_DARK * 0.9],
]

## The app is started four times. The first start runs every stage. The others are short, and only
## compare today's lighting with shaders that work out the sun themselves.
const STARTS: Array[String] = ["every stage, today's lighting", "short, own sun", "short, today's lighting", "short, own sun again"]
const COUNTER := "user://timing_start.txt"
var _start := clampi(FileAccess.get_file_as_string(COUNTER).to_int(), 0, 3) if FileAccess.file_exists(COUNTER) else 0

var _screen: RegionScreen
var _ground: Ground
var _camera: MapCamera
var _centre := Vector3.ZERO
var _models: Node3D
var _crews: Array[Node3D] = []
var _parts: Array[MeshInstance3D] = []
var _grounds := {}
var _light: GroundLight
var _walking := false
## What was shown before, so that only the first time is reported.
var _seen := {}
var _frames: Array[int] = []
var _gpu: Array[float] = []
var _last := 0
var _note := Label.new()


func _ready() -> void:
	process_priority = -1000
	Engine.max_fps = 60
	var layer := CanvasLayer.new()
	layer.layer = 100
	add_child(layer)
	_note.text = "Measuring. Please do not touch the screen."
	_note.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	_note.grow_horizontal = Control.GROW_DIRECTION_BOTH
	layer.add_child(_note)
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	await _measure()
	# Only now, so that a start that was cut short runs again.
	var counter := FileAccess.open(COUNTER, FileAccess.WRITE)
	counter.store_string(str(_start + 1))
	counter.close()
	_say("done, start %d of 4" % (_start + 1))
	if _quick:
		get_tree().quit()
	_note.text = "Finished. You can close the game."


func _process(_delta: float) -> void:
	if _walking:
		_walk()
	var now := Time.get_ticks_usec()
	if _last > 0:
		_frames.append(now - _last)
		_gpu.append(RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid()))
	_last = now


func _measure() -> void:
	_say("start %d of 4: %s" % [_start + 1, STARTS[_start]])
	_say("version %s, planet seed %s, run seed %d, %s, %s, %s renderer, screen %s at %.0f Hz, limit %d" % [
		ProjectSettings.get_setting("application/config/version", "unknown"), SEED, RUN_SEED, OS.get_model_name(),
		RenderingServer.get_video_adapter_name(), RenderingServer.get_current_rendering_method(),
		DisplayServer.window_get_size(), DisplayServer.screen_get_refresh_rate(), Engine.max_fps])
	await _wait(WARM_UP_SECONDS)
	await _memory("empty")
	if _start > 0:
		await _time_lighting("own sun" in STARTS[_start])
		return
	await _time_looks()
	await _time_globe()
	await _memory("after the last stage")


## One view with the old and the new art. New art is loaded only when it is first shown.
func _time_looks() -> void:
	await _open()
	_grounds["old"] = _ground.material_override
	_seen["old ground"] = true
	for place in 2:
		_grounds["old"].set_shader_parameter(["dark_colours", "light_colours"][place],
				PackedColorArray(_old_colours.map(func(pair: Array) -> Color: return pair[place])))
	var order: Array[int] = [1, 2, 3, 4, 4, 3, 2, 1]
	await _run_stages(order)
	await _show_models("new")
	await _show_ground("new")
	var sun: DirectionalLight3D = _screen.find_children("*", "DirectionalLight3D", true, false)[0]
	RenderingServer.directional_shadow_atlas_set_size(2048, true)
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	sun.directional_shadow_max_distance = 320.0
	_ground.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	_forget()
	sun.shadow_enabled = true
	await _first("the sun's shadows")
	await _wait(WARM_UP_SECONDS)
	await _record("run 9, stage 6, %s, camera %.0f m away" % [STAGES[6], _camera.distance()], _still)
	await _memory("after stage 6")
	await _close(_screen)


## Only the new art, with one kind of lighting from the first frame on.
func _time_lighting(own_sun: bool) -> void:
	LandMaterial.folder = "res://art/terrain/"
	if own_sun:
		LandMaterial.shader_file = "land_sun.gdshader"
		var shared: ShaderMaterial = load("res://art/surface/model.tres")
		shared.shader = load("res://art/surface/model_sun.gdshader")
		_seen["shared"] = shared
	await _open()
	_grounds["new"] = _ground.material_override
	_add_light()
	var order: Array[int] = [2, 3, 4, 3, 2]
	await _run_stages(order)
	await _close(_screen)


func _open() -> void:
	_screen = await _open_region("looks", true, false)
	_ground = _screen.find_children("*", "Ground", true, false)[0]
	_camera = _screen.find_children("*", "MapCamera", true, false)[0]
	_centre = _camera.looking_at()


func _add_light() -> void:
	_light = GroundLight.new(_ground.size_in_metres().x)
	_screen.add_child(_light)
	_light.shine_on(_grounds["new"])


## Runs them in this order, and reads the memory the first time a stage loads something.
func _run_stages(order: Array[int]) -> void:
	var measured := {4: true}
	for run in order.size():
		var stage := order[run]
		await _show_models("old" if stage == 1 else "new")
		await _show_ground("old" if stage == 1 else "new")
		await _show_light(stage >= 3)
		if stage == 4:
			_camera.look_at_ground(_centre + GLOWS_AT)
			_camera.zoom_at(get_viewport().get_visible_rect().size / 2.0, 0.01)
		else:
			_camera.go_to(_centre)
		await _wait(WARM_UP_SECONDS)
		await _record("run %d, stage %d, %s, camera %.0f m away" % [run + 1, stage, STAGES[stage], _camera.distance()], _still)
		if stage not in measured:
			measured[stage] = true
			await _memory("after stage %d" % stage)


const STAGES := {
	1: "old models, old ground", 2: "new models, new ground, no shadows",
	3: "new, 55 shadows, 128 glows, crews walking", 4: "as 3, close",
	6: "as 2, with the sun's real shadows",
}


## Shows 12 crews, 10 drills, 5 beacons and 4 trucks, in place of the ones before.
func _show_models(look: String) -> void:
	if _models != null and _models.name == look:
		return
	var start := Time.get_ticks_usec()
	for kind: String in NEW:
		_seen[look + kind] = load(OLD + kind + ".glb" if look == "old" else NEW[kind])
	_seen[look + "crew"] = load(OLD + "crew.glb" if look == "old" else CrewModel.STANDING)
	if look + " models" not in _seen:
		_say("%s models: loaded in %.0f ms" % [look, (Time.get_ticks_usec() - start) / 1000.0])
		await _wait(1.0)
	if _models != null:
		_models.name = "gone"
		_models.queue_free()
	_forget()
	_models = Node3D.new()
	_models.name = look
	_screen.add_child(_models)
	_crews.clear()
	for i in 31:
		var kind := "truck" if i >= 27 else ("beacon" if i % 5 == 2 and i < 25 else ("drill" if i % 5 in [0, 3] and i < 25 else "crew"))
		var model: Node3D
		if kind == "crew" and look == "new":
			model = CrewModel.new()
		else:
			model = _seen[look + kind].instantiate()
			if kind == "crew":
				model.scale = Vector3.ONE * 6.0 / 1.8
		if kind == "crew":
			_crews.append(model)
		_models.add_child(model)
		var row := i / 5 if i < 27 else 5 + (i - 27) / 2
		model.position = _on_ground(_centre + Vector3((i % 5 - 2) * 13.0, 0.0, (row - 2.5) * 16.0))
		model.set_meta("home", model.position)
	_parts.assign(_models.find_children("*", "MeshInstance3D", true, false).filter(
			func(part: MeshInstance3D) -> bool: return part.is_visible_in_tree()))
	await _first(look + " models")


func _show_ground(look: String) -> void:
	if _grounds.get(look) == _ground.material_override:
		return
	if look not in _grounds:
		LandMaterial.folder = "res://art/terrain/"
		var start := Time.get_ticks_usec()
		_grounds[look] = LandMaterial.new(Ground.land.ground, Ground.land.tiles_per_side, Ground.land.fall_risk)
		_add_light()
		_say("%s ground: loaded in %.0f ms" % [look, (Time.get_ticks_usec() - start) / 1000.0])
		await _wait(1.0)
	_forget()
	_ground.material_override = _grounds[look]
	await _first(look + " ground")


## A shadow under every model, 128 glows close together, and crews that walk in circles.
func _show_light(on: bool) -> void:
	if on == _walking:
		return
	_forget()
	_walking = on
	if not on:
		_light.clear()
		for crew in _crews:
			if is_instance_valid(crew):
				crew.position = crew.get_meta("home")
		return
	for i in 128:
		_light.show_glow("pile %d" % i, _centre + GLOWS_AT + Vector3(i % 12 - 5.5, 0.0, i / 12 - 5.0) * 3.0, 5.0, 3)
	for part in _parts:
		_light.show_shadow(part, part.mesh, part.global_transform)
	await _first("shadows and glows")


func _walk() -> void:
	var turn := Time.get_ticks_msec() / 2000.0
	for crew in _crews:
		var way := Vector3(cos(turn), 0.0, sin(turn))
		crew.position = _on_ground(crew.get_meta("home") + way * 5.0)
		crew.face(Vector3(-way.z, 0.0, way.x))
	for part in _parts:
		_light.show_shadow(part, part.mesh, part.global_transform)


func _on_ground(place: Vector3) -> Vector3:
	return Ground.to_world(place.x * Ground.UNITS_PER_METRE, place.z * Ground.UNITS_PER_METRE)


## Reports the first second after something new appeared.
func _first(what: String) -> void:
	await _wait(1.0)
	if what not in _seen:
		_seen[what] = true
		_say("%s, first shown: %s" % [what, _smoothness()])


## Last, because it has shaders of its own.
func _time_globe() -> void:
	_forget()
	var screen: GlobeScreen = load("res://scenes/globe/globe_screen.tscn").instantiate()
	screen.planet_seed = SEED
	screen.planet_size = 4
	add_child(screen)
	await screen._link.globe_ready
	await _wait(WARM_UP_SECONDS)
	_say("globe, opening: %s" % _smoothness())
	var landed := [0]
	screen._link.land_ready.connect(func(_land: Dictionary) -> void: landed[0] = Time.get_ticks_usec())
	var regions: Array[int] = [0, 4, 6]
	for i in regions.size():
		screen.choose(regions[i])
		await _wait(1.5)
		_forget()
		var start := Time.get_ticks_usec()
		screen.open_region(regions[i])
		while screen.mode != GlobeScreen.Mode.REGION:
			await get_tree().process_frame
		_say("zoom %d, to region %d: %.2f s, land after %.0f ms, %s" % [i + 1, regions[i],
				(Time.get_ticks_usec() - start) / 1e6, (landed[0] - start) / 1000.0, _smoothness()])
		await _wait(0.5)
		screen.leave_region()
		while screen.mode != GlobeScreen.Mode.GLOBE:
			await get_tree().process_frame
	screen.queue_free()
	await _wait(1.0)


func _close(screen: Node) -> void:
	screen.queue_free()
	await _wait(0.5)


func _open_region(what: String, land: bool, models: bool) -> RegionScreen:
	Looks.land = land
	Looks.models = models
	var screen: RegionScreen = load("res://scenes/region/region_screen.tscn").instantiate()
	add_child(screen)
	await get_tree().process_frame
	var link: SimLink = screen.get_node("SimLink")
	var problem := link.start(RUN_SEED)
	if not problem.is_empty():
		_say("FAILED: %s: %s" % [what, problem])
		return screen
	link.set_paused(true)
	var warnings := 0
	var was := ""
	while warnings < 2:
		link._report(link._sim.advance(1))
		link.advanced.emit(link.step())
		var now := link.snapshot()
		if now.outcome != null:
			_say("FAILED: %s: the run ended before the second warning" % what)
			break
		if now.phase == "warning" and was != "warning":
			warnings += 1
		was = now.phase
		if link.step() % 50 == 0:
			await get_tree().process_frame
	await _wait(WARM_UP_SECONDS)
	return screen


func _record(what: String, seconds: float) -> void:
	if _quick:
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png("user://%s.png" % what.left(12))
	_forget()
	await _wait(seconds)
	_say("%s: %s, %d draw calls, %d triangles" % [what, _smoothness(),
		Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
		Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME)])


## Waits after each line, so that the memory of the whole app can be read from outside too.
func _memory(what: String) -> void:
	_say("memory, %s: video %.1f MB, textures %.1f MB, buffers %.1f MB, Godot's own %.1f MB. Waiting %.0f s" % [what,
		Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED) / 1e6,
		Performance.get_monitor(Performance.RENDER_TEXTURE_MEM_USED) / 1e6,
		Performance.get_monitor(Performance.RENDER_BUFFER_MEM_USED) / 1e6,
		Performance.get_monitor(Performance.MEMORY_STATIC) / 1e6, _memory_wait])
	await _wait(_memory_wait)


func _forget() -> void:
	_frames.clear()
	_gpu.clear()


func _smoothness() -> String:
	if _frames.is_empty():
		return "no frames"
	var frames := _frames.duplicate()
	frames.sort()
	var gpu := _gpu.duplicate()
	gpu.sort()
	var late: Array[String] = []
	var at := 0
	var late_count := 0
	for length in _frames:
		at += length
		late_count += int(length > 33_000)
		# Android cuts long lines.
		if length > 33_000 and late.size() < 40:
			late.append("%.1f ms at %.1f s" % [length / 1000.0, at / 1e6])
	var over_17 := frames.filter(func(length: int) -> bool: return length > 17_000).size()
	return "%d frames, median %.1f ms, 99th percentile %.1f ms, slowest %.1f ms, %d over 17 ms, %d over 33 ms [%s], GPU median %.2f ms, GPU slowest %.2f ms" % [
		frames.size(), frames[frames.size() / 2] / 1000.0, frames[frames.size() * 99 / 100] / 1000.0,
		frames[-1] / 1000.0, over_17, late_count, ", ".join(late), gpu[gpu.size() / 2], gpu[-1]]


func _wait(seconds: float) -> void:
	await get_tree().create_timer(seconds).timeout


func _say(what: String) -> void:
	print("TIMING ", what)
