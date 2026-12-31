extends Node
## Finds what still makes this device wait at its first New run, by itself. For one test build only:
## this branch is never merged. Every result is a line in Godot's log that starts with TIMING.
##
## Every start asks which test to run, with one large button for each, and closes the game after it.

const SEED := "1"
const WARM_UP_SECONDS := 3.0
const SLOW_USEC := 33_000
## One line each, or the log would be flooded.
const SLOW_LINES := 60
const SWAPPY := "display/window/frame_pacing/android/swappy_mode"
const OVERRIDE := "user://override.cfg"
const PACING_TEST := 7
const TESTS: Array[String] = [
	"1: Plain look, New run 10 s after the menu",
	"2: New look, New run 10 s after the menu",
	"3: Test 2 again, WITHOUT clearing the data",
	"4: New look, New run 1 s after the menu",
	"5: New look, 10 s, nothing prepared",
	"6: New look, 10 s, everything prepared is also drawn once",
	"7: Globe before any region, then 5 s of standing",
	"8: Test 7 without automatic frame rate. Closes, then start again",
]
const COUNTERS: Dictionary[String, Performance.Monitor] = {
	"canvas": Performance.PIPELINE_COMPILATIONS_CANVAS,
	"mesh": Performance.PIPELINE_COMPILATIONS_MESH,
	"surface": Performance.PIPELINE_COMPILATIONS_SURFACE,
	"draw": Performance.PIPELINE_COMPILATIONS_DRAW,
	"specialization": Performance.PIPELINE_COMPILATIONS_SPECIALIZATION,
}


## What one frame took, from the start of its scripts to the start of the next one's.
class Frame:
	var length := 0
	## Until Godot began to draw: scripts, physics, sound and the screen's layout.
	var before_draw := 0
	## From then until Godot had handed the picture over.
	var draw := 0
	var setup := 0.0
	var gpu := 0.0
	var made: Array[int] = []


## Prepares the same things in the same way, and then also shows each one for one frame.
class DrawnRehearsal:
	extends ShaderRehearsal
	var drawn := 0
	var pictures: Array[Image] = []
	var keep_pictures := false
	var _to_draw: Array[GeometryInstance3D] = []
	var _shown: GeometryInstance3D
	var _is_lit := false

	func _ready() -> void:
		super()
		size = Vector2i(64, 64)

	func _prepare_next() -> void:
		var all_made := _waiting.is_empty()
		super()
		if not all_made or _frames_to_wait > 0:
			return
		_frames_to_wait = FRAMES_BETWEEN
		if not _is_lit:
			_light()
		if _shown != null:
			if keep_pictures:
				pictures.append(get_texture().get_image())
			_shown.hide()
			_shown = null
		if drawn < _to_draw.size():
			_shown = _to_draw[drawn]
			_shown.show()
			drawn += 1
			render_target_update_mode = UPDATE_ONCE

	## Like the region screen's own, so that the driver meets the same kind of picture.
	func _light() -> void:
		_is_lit = true
		for part in get_children():
			if part is GeometryInstance3D:
				_to_draw.append(part)
		var sun := DirectionalLight3D.new()
		sun.rotation = Vector3(-0.6432, -1.2135, 0)
		sun.light_energy = 1.3
		add_child(sun)
		var surroundings := WorldEnvironment.new()
		surroundings.environment = Environment.new()
		surroundings.environment.background_mode = Environment.BG_COLOR
		surroundings.environment.background_color = Color(0.09, 0.09, 0.1)
		surroundings.environment.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
		surroundings.environment.ambient_light_color = Color.WHITE
		surroundings.environment.ambient_light_energy = 0.5
		add_child(surroundings)

	## A triangle that fills the picture, in place of one without a size.
	func _make_part(holds: int, make_material: Callable, kind: Mesh.PrimitiveType) -> GeometryInstance3D:
		var part: MeshInstance3D = super(holds, make_material, kind)
		var arrays := (part.mesh as ArrayMesh).surface_get_arrays(0)
		arrays[Mesh.ARRAY_VERTEX] = PackedVector3Array([Vector3(-6, -4, 0), Vector3(0, 6, 0), Vector3(6, -4, 0)])
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(kind, arrays)
		part.mesh = mesh
		part.position = Vector3(0, 0, -2)
		return part

	func _at_any_distance(part: GeometryInstance3D) -> GeometryInstance3D:
		part.position = Vector3(0, 0, -2)
		return super(part)


## Shorter waits, to try the script itself: pass `-- quick 1`, with the test's number.
var _arguments := OS.get_cmdline_user_args()
var _quick := "quick" in _arguments

var _frames: Array[Frame] = []
var _began := 0
var _draw_began := 0
var _draw_ended := 0
var _counts: Array[int] = []
var _note := Label.new()
var _choices := VBoxContainer.new()


func _ready() -> void:
	process_priority = -1000
	Engine.max_fps = 60
	RenderingServer.frame_pre_draw.connect(func() -> void: _draw_began = Time.get_ticks_usec())
	RenderingServer.frame_post_draw.connect(func() -> void: _draw_ended = Time.get_ticks_usec())
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	_counts = _count()
	var layer := CanvasLayer.new()
	layer.layer = 100
	add_child(layer)
	_choices.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT, Control.PRESET_MODE_MINSIZE, 24)
	layer.add_child(_choices)
	for test in TESTS.size():
		var button := Button.new()
		button.text = TESTS[test]
		button.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		button.size_flags_vertical = Control.SIZE_EXPAND_FILL
		button.pressed.connect(_run.bind(test), CONNECT_ONE_SHOT)
		_choices.add_child(button)
	_note.text = "Measuring. Please do not touch the screen."
	_note.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	_note.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_note.hide()
	layer.add_child(_note)
	if FileAccess.file_exists(OVERRIDE):
		_run(PACING_TEST)
	elif _quick:
		_run(_arguments[-1].to_int() - 1)
	else:
		_say("ready, choose a test")


func _process(_delta: float) -> void:
	var now := Time.get_ticks_usec()
	var counts := _count()
	if _began > 0:
		var frame := Frame.new()
		frame.length = now - _began
		if _draw_began > _began:
			frame.before_draw = _draw_began - _began
			frame.draw = _draw_ended - _draw_began
		frame.setup = RenderingServer.get_frame_setup_time_cpu()
		frame.gpu = RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid())
		for i in counts.size():
			frame.made.append(counts[i] - _counts[i])
		_frames.append(frame)
	_counts = counts
	_began = now


func _run(test: int) -> void:
	_choices.hide()
	_note.show()
	if test == PACING_TEST and not FileAccess.file_exists(OVERRIDE):
		var settings := FileAccess.open(OVERRIDE, FileAccess.WRITE)
		settings.store_string("[display]\n\nwindow/frame_pacing/android/swappy_mode=0\n")
		settings.close()
		_say("test 8 is set up. The game closes now: start it again WITHOUT clearing its data")
		await _wait(1.0)
		get_tree().quit()
		return
	_say("test %s" % TESTS[test])
	_say("version %s, planet seed %s, %s, %s, %s renderer, screen %s at %.0f Hz, limit %d, frame pacing mode %d" % [
		ProjectSettings.get_setting("application/config/version", "unknown"), SEED, OS.get_model_name(),
		RenderingServer.get_video_adapter_name(), RenderingServer.get_current_rendering_method(),
		DisplayServer.window_get_size(), DisplayServer.screen_get_refresh_rate(), Engine.max_fps,
		ProjectSettings.get_setting_with_override(SWAPPY)])
	if test == PACING_TEST and int(ProjectSettings.get_setting_with_override(SWAPPY)) != 0:
		_say("FAILED: the frame pacing mode was not changed, so this repeats test 7")
	_say("kept from earlier starts: %s" % _kept())
	await _wait(WARM_UP_SECONDS)
	match test:
		0: await _time_new_run(10.0, false)
		1, 2: await _time_new_run(10.0, true)
		3: await _time_new_run(1.0, true)
		4: await _time_new_run(10.0, true, "nothing")
		5: await _time_new_run(10.0, true, "drawn")
		_: await _time_globe()
	_say("kept now: %s" % _kept())
	_say("done, test %d" % (test + 1))
	if test == PACING_TEST:
		DirAccess.remove_absolute(OVERRIDE)
	# Closing normally lets Godot keep the pipelines it has made, which test 3 needs.
	await _wait(1.0)
	get_tree().quit()


## The real game from its menu on. `rehearsal` is how the menu prepares the map: as the game does,
## not at all ("nothing"), or with each thing also drawn ("drawn").
func _time_new_run(menu_seconds: float, new_look: bool, rehearsal := "as the game does") -> void:
	Looks.land = new_look
	Looks.models = new_look
	_forget()
	var main: Main = load("res://scenes/main.tscn").instantiate()
	add_child(main)
	# They would change the frame rate and the resolution while this measures.
	main.frame_saver.set_process(false)
	main.map_sharpness.set_process(false)
	Engine.max_fps = 60
	var preparing: ShaderRehearsal
	for part in main.get_children():
		if part is ShaderRehearsal:
			preparing = part
	if preparing == null:
		_say("FAILED: the menu prepares nothing")
		return
	# It has prepared nothing yet, because it waits for some frames first.
	if rehearsal != "as the game does":
		main.remove_child(preparing)
		preparing.free()
		preparing = null
	if rehearsal == "drawn":
		preparing = DrawnRehearsal.new()
		(preparing as DrawnRehearsal).keep_pictures = _quick
		main.add_child(preparing)
	await _wait(1.0)
	_say_frames("menu, first second")
	if menu_seconds > 1.0:
		_forget()
		await _wait(menu_seconds - 1.0)
		_say_frames("menu, until %.0f s" % menu_seconds)
	if preparing == null:
		_say("prepared: nothing")
	else:
		var drawn := preparing as DrawnRehearsal
		_say("prepared: %d things, %d still waiting, %s drawn" % [
			preparing.find_children("*", "GeometryInstance3D", true, false).size(), preparing._waiting.size(),
			drawn.drawn if drawn != null else "none"])
		if _quick and drawn != null:
			for i in drawn.pictures.size():
				drawn.pictures[i].save_png("user://drawn_%d.png" % i)
	_say("pipelines made so far, just before New run: %s" % _in_words(_count()))
	_forget()
	_open_region(main)
	await RenderingServer.frame_post_draw
	_say("new run, first drawn frame: drawn in %.0f ms, Godot's setup %.1f ms" % [
		(Time.get_ticks_usec() - _draw_began) / 1000.0, RenderingServer.get_frame_setup_time_cpu()])
	await _wait(5.0)
	_say_frames("new run, %.0f s after the menu, first 5 s" % menu_seconds)
	_say("pipelines made so far, 5 s into the run: %s" % _in_words(_count()))
	if _quick:
		get_viewport().get_texture().get_image().save_png("user://new_run.png")
	main.queue_free()
	await _wait(0.5)


## What Main.show_screen does when New run is pressed, with a clock between its steps.
func _open_region(main: Main) -> void:
	var clock: Array[int] = [Time.get_ticks_usec()]
	main.remove_child(main.screen)
	main.screen.queue_free()
	clock.append(Time.get_ticks_usec())
	var scene: PackedScene = load(Main.SCREENS[&"region"])
	clock.append(Time.get_ticks_usec())
	main.screen = scene.instantiate()
	clock.append(Time.get_ticks_usec())
	main.screen.connect(&"screen_wanted", main.show_screen, CONNECT_DEFERRED)
	main.screen.connect(&"settings_wanted", main.open_settings)
	main.add_child(main.screen)
	clock.append(Time.get_ticks_usec())
	main.screen.call(&"open_with", {"new": true})
	clock.append(Time.get_ticks_usec())
	main._play_menu_music(false)
	clock.append(Time.get_ticks_usec())
	var steps: Array[String] = ["menu taken away", "scene loaded", "scene's parts made", "screen added", "run started", "music changed"]
	var words: Array[String] = []
	for i in steps.size():
		words.append("%s in %.0f ms" % [steps[i], (clock[i + 1] - clock[i]) / 1000.0])
	_say("new run, steps: %s" % ", ".join(words))


func _time_globe() -> void:
	_say("pipelines made so far, just before the globe: %s" % _in_words(_count()))
	_forget()
	var start := Time.get_ticks_usec()
	var screen: GlobeScreen = load("res://scenes/globe/globe_screen.tscn").instantiate()
	screen.planet_seed = SEED
	screen.planet_size = 4
	add_child(screen)
	await screen._link.globe_ready
	_say("globe ready after %.0f ms" % ((Time.get_ticks_usec() - start) / 1000.0))
	await _wait(WARM_UP_SECONDS)
	_say_frames("globe, opening")
	_forget()
	await _wait(5.0)
	_say_frames("globe, standing for 5 s")
	screen.queue_free()
	await _wait(0.5)


func _count() -> Array[int]:
	var counts: Array[int] = []
	for counter: Performance.Monitor in COUNTERS.values():
		counts.append(int(Performance.get_monitor(counter)))
	return counts


func _in_words(counts: Array[int]) -> String:
	var words: Array[String] = []
	for i in counts.size():
		if counts[i] != 0:
			words.append("%s %d" % [COUNTERS.keys()[i], counts[i]])
	return "none" if words.is_empty() else ", ".join(words)


## The shaders and pipelines that this device has kept on its storage.
func _kept() -> String:
	var words: Array[String] = []
	for folder: String in ["user://vulkan", "user://shader_cache"]:
		var sizes := _sizes(folder)
		words.append("%s %d files, %.0f KB" % [folder.get_file(), sizes.size(), sizes.reduce(func(sum: int, size: int) -> int: return sum + size, 0) / 1024.0])
	return "; ".join(words)


func _sizes(folder: String) -> Array[int]:
	var sizes: Array[int] = []
	if not DirAccess.dir_exists_absolute(folder):
		return sizes
	for file in DirAccess.get_files_at(folder):
		sizes.append(FileAccess.get_file_as_bytes(folder.path_join(file)).size())
	for inner in DirAccess.get_directories_at(folder):
		sizes.append_array(_sizes(folder.path_join(inner)))
	return sizes


func _forget() -> void:
	_frames.clear()


func _say_frames(what: String) -> void:
	var frames := _frames.duplicate()
	if frames.is_empty():
		_say("%s: no frames" % what)
		return
	var lengths: Array[int] = []
	var gpu: Array[float] = []
	var made: Array[int] = [0, 0, 0, 0, 0]
	for frame: Frame in frames:
		lengths.append(frame.length)
		gpu.append(frame.gpu)
		for i in made.size():
			made[i] += frame.made[i]
	lengths.sort()
	gpu.sort()
	var slow := lengths.filter(func(length: int) -> bool: return length > SLOW_USEC).size()
	_say("%s: %d frames, median %.1f ms, 99th percentile %.1f ms, slowest %.1f ms, %d over 17 ms, %d over 33 ms, GPU median %.2f ms, GPU slowest %.2f ms, pipelines made: %s" % [
		what, lengths.size(), lengths[lengths.size() / 2] / 1000.0, lengths[lengths.size() * 99 / 100] / 1000.0, lengths[-1] / 1000.0,
		lengths.filter(func(length: int) -> bool: return length > 17_000).size(), slow, gpu[gpu.size() / 2], gpu[-1], _in_words(made)])
	var at := 0
	var told := 0
	for frame: Frame in frames:
		at += frame.length
		if frame.length > SLOW_USEC and told < SLOW_LINES:
			told += 1
			_say("  slow frame, ends at %.2f s: %.1f ms = %.1f before drawing + %.1f drawing + %.1f waiting. Godot's setup %.1f ms, pipelines made: %s" % [
				at / 1e6, frame.length / 1000.0, frame.before_draw / 1000.0, frame.draw / 1000.0,
				(frame.length - frame.before_draw - frame.draw) / 1000.0, frame.setup, _in_words(frame.made)])
	if slow > told:
		_say("  and %d more slow frames" % (slow - told))


func _wait(seconds: float) -> void:
	await get_tree().create_timer(minf(seconds, 3.0) if _quick else seconds).timeout


func _say(what: String) -> void:
	print("TIMING ", what)
