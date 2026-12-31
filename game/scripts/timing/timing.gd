extends Node
## Times this device's first use of the game's shaders, by itself. For one test build only: this
## branch is never merged. Every result is a line in Godot's log that starts with TIMING.
##
## Every start asks which test to run, with one large button for each. Each test needs a fresh
## install or cleared data, because the phone keeps the shaders it has prepared.

const SEED := "1"
const RUN_SEED := 1
const WARM_UP_SECONDS := 3.0
const TESTS: Array[String] = [
	"1: New run 2 s after the menu, then a whole fall",
	"2: New run 10 s after the menu",
	"3: New run 10 s after the menu, nothing prepared",
	"4: Globe before any region",
	"5: New run 10 s after the menu, plain look as in today's game",
	"6: Waves of enemies",
]

class LastInFrame:
	extends Node
	signal reached
	func _process(_delta: float) -> void:
		reached.emit()

## Shorter waits, to try the script itself: pass `-- quick 1`, with the test's number.
var _arguments := OS.get_cmdline_user_args()
var _quick := "quick" in _arguments
var _memory_wait := 0.5 if _quick else 10.0

var _frames: Array[int] = []
var _gpu: Array[float] = []
var _last := 0
## How long all the game's _process functions took in each frame, in microseconds.
var _scripts: Array[int] = []
var _began := 0
## Godot's own TIME_PROCESS, which it sets once a second to the slowest frame of that second.
var _godot_process: Array[float] = []
var _note := Label.new()
var _choices := VBoxContainer.new()


func _ready() -> void:
	process_priority = -1000
	var last := LastInFrame.new()
	last.process_priority = 1000
	last.reached.connect(func() -> void: _scripts.append(Time.get_ticks_usec() - _began))
	add_child(last)
	Engine.max_fps = 60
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
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(), true)
	if _quick:
		_run(_arguments[-1].to_int() - 1)


func _process(_delta: float) -> void:
	var now := Time.get_ticks_usec()
	if _last > 0:
		_frames.append(now - _last)
		_gpu.append(RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid()))
	_last = now
	_began = now
	_godot_process.append(Performance.get_monitor(Performance.TIME_PROCESS))


func _run(test: int) -> void:
	_choices.hide()
	_note.show()
	_say("test %s" % TESTS[test])
	_say("version %s, planet seed %s, run seed %d, %s, %s, %s renderer, screen %s at %.0f Hz, limit %d" % [
		ProjectSettings.get_setting("application/config/version", "unknown"), SEED, RUN_SEED, OS.get_model_name(),
		RenderingServer.get_video_adapter_name(), RenderingServer.get_current_rendering_method(),
		DisplayServer.window_get_size(), DisplayServer.screen_get_refresh_rate(), Engine.max_fps])
	await _wait(WARM_UP_SECONDS)
	match test:
		0: await _time_new_run(2.0, true, true)
		1: await _time_new_run(10.0, true, false)
		2: await _time_new_run(10.0, false, false)
		3: await _time_globe()
		4: await _time_new_run(10.0, false, false, false)
		5: await _time_waves()
	_say("done, test %d" % (test + 1))
	if _quick:
		get_tree().quit()
	_note.text = "Finished. You can close the game."


## The real game from its menu on, with the new look. The first second of the menu is told apart,
## because it holds the menu's own start.
func _time_new_run(menu_seconds: float, prepared: bool, whole_fall: bool, new_look := true) -> void:
	Looks.land = prepared
	Looks.models = new_look
	_forget()
	var main: Main = load("res://scenes/main.tscn").instantiate()
	add_child(main)
	Looks.land = new_look
	# They would change the frame rate and the resolution while this measures.
	main.frame_saver.set_process(false)
	main.map_sharpness.set_process(false)
	Engine.max_fps = 60
	_say("shaders prepared in the menu: %s" % main.get_children().any(func(part: Node) -> bool: return part is ShaderRehearsal))
	await _wait(1.0)
	_say("menu, first second: %s" % _smoothness())
	_forget()
	await _wait(menu_seconds - 1.0)
	_say("menu, until %.0f s: %s" % [menu_seconds, _smoothness()])
	_forget()
	var start := Time.get_ticks_usec()
	var scene: PackedScene = load(Main.SCREENS[&"region"])
	var loaded := Time.get_ticks_usec()
	main.show_screen(&"region", {"new": true})
	_say("region screen: scene loaded in %.0f ms, then opened and run started in %.0f ms" % [
			(loaded - start) / 1000.0, (Time.get_ticks_usec() - loaded) / 1000.0])
	await _wait(5.0)
	scene = null
	_say("new run, %.0f s after the menu, first 5 s: %s" % [menu_seconds, _smoothness()])
	await _memory("region screen, just opened")
	if whole_fall:
		await _time_fall(main.screen)
	_say("the region screen stays for 20 s: read SurfaceFlinger now")
	await _wait(1.0 if _quick else 20.0)
	main.queue_free()
	await _wait(1.0)


## From the second warning, with metal and craters from the first fall, until salvage.
func _time_fall(screen: RegionScreen) -> void:
	var link: SimLink = screen.get_node("SimLink")
	var problem := link.start(RUN_SEED)
	if not problem.is_empty():
		_say("FAILED: %s" % problem)
		return
	link.set_paused(true)
	var warnings := 0
	var was := ""
	while warnings < 2:
		link._report(link._sim.advance(1))
		link.advanced.emit(link.step())
		var now := link.snapshot()
		if now.outcome != null:
			_say("FAILED: the run ended before the second warning")
			return
		if now.phase == "warning" and was != "warning":
			warnings += 1
		was = now.phase
		if link.step() % 50 == 0:
			await get_tree().process_frame
	await _wait(WARM_UP_SECONDS)
	_forget()
	link.set_paused(false)
	var end := Time.get_ticks_msec() + 120_000
	while link.snapshot().phase in ["warning", "fall"] and link.snapshot().outcome == null and Time.get_ticks_msec() < end:
		await get_tree().process_frame
	await _wait(2.0)
	_say("whole fall: until %s at step %d, %s, %d draw calls, %d triangles" % [link.snapshot().phase, link.step(), _smoothness(),
		Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
		Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME)])
	await _memory("after the fall")


func _time_globe() -> void:
	_forget()
	var screen: GlobeScreen = load("res://scenes/globe/globe_screen.tscn").instantiate()
	screen.planet_seed = SEED
	screen.planet_size = 4
	add_child(screen)
	await screen._link.globe_ready
	await _wait(WARM_UP_SECONDS)
	_say("globe, opening: %s" % _smoothness())
	_forget()
	await _wait(5.0)
	_say("globe, standing for 5 s before the first zoom: %s" % _smoothness())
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


## The new look, with the rules of data/timing_waves.json: 40 enemies that walk slower than in the
## game and cannot be beaten, so that all of them walk for as long as this measures.
func _time_waves() -> void:
	OS.set_environment("SLAGFALL_WAVES", "1")
	Looks.land = true
	Looks.models = true
	var screen: RegionScreen = load("res://scenes/region/region_screen.tscn").instantiate()
	add_child(screen)
	await get_tree().process_frame
	var link: SimLink = screen.get_node("SimLink")
	await _time_wave_stages(link)
	# The same moment of the same run again.
	await _to_salvage(link)
	await _time_stage(link, "5, without enemies again")
	_say("the region screen stays for 20 s: read SurfaceFlinger now")
	await _wait(1.0 if _quick else 20.0)
	screen.queue_free()
	await _wait(1.0)


func _time_wave_stages(link: SimLink) -> void:
	await _to_salvage(link)
	await _time_stage(link, "1, without enemies")
	await _forward(link, func(now: Dictionary) -> bool: return now.waves.here != null and now.waves.here.to_come == now.waves.here.count - 1)
	_forget()
	link.set_paused(false)
	await _wait(5.0)
	link.set_paused(true)
	_say("waves, the first enemies appear, 5 s: %s" % _smoothness())
	await _forward(link, func(now: Dictionary) -> bool: return now.waves.here != null and now.waves.here.to_come == 0)
	await _time_stage(link, "2, 40 enemies walking")
	await _time_stage(link, "3, the same 40 paused", true)
	await _time_stage(link, "4, 40 walking again")
	await _forward(link, func(now: Dictionary) -> bool: return now.phase == "fall")
	_look_along(link, link.snapshot().waves.here.route, 4000.0)
	await _wait(1.0)
	if _quick:
		get_viewport().get_texture().get_image().save_png("user://waves_6.png")
	_forget()
	link.set_paused(false)
	var before := _state(link)
	while link.snapshot().phase == "fall" and link.snapshot().outcome == null:
		await get_tree().process_frame
	link.set_paused(true)
	_say("waves 6, 40 walking while slag falls: from %s to %s" % [before, _state(link)])
	_say_smoothness("waves 6")


## Starts the run and goes to the salvage before the wave's calm, with the metal of three falls.
func _to_salvage(link: SimLink) -> void:
	var problem := link.start(RUN_SEED)
	if not problem.is_empty():
		_say("FAILED: %s" % problem)
	link.set_paused(true)
	await _forward(link, func(now: Dictionary) -> bool: return now.phase == "salvage" and now.fall == 3)
	if link.snapshot().waves.coming != null:
		_look_along(link, link.snapshot().waves.coming.route, 1800.0)


## Moves the camera to the middle of where the 40 enemies are, this far along their way.
func _look_along(link: SimLink, route: Array, way: float) -> void:
	for corner in route.size() - 1:
		var from := Vector2(route[corner].x, route[corner].y)
		var to := Vector2(route[corner + 1].x, route[corner + 1].y)
		if way <= from.distance_to(to):
			var at := from.move_toward(to, way)
			(link.get_parent().get_node("MapCamera") as MapCamera).go_to(Ground.to_world(at.x, at.y))
			return
		way -= from.distance_to(to)


func _forward(link: SimLink, reached: Callable) -> void:
	while not reached.call(link.snapshot()):
		if link.snapshot().outcome != null:
			_say("FAILED: the run ended at step %d" % link.step())
			return
		link._report(link._sim.advance(1))
		link.advanced.emit(link.step())
		if link.step() % 50 == 0:
			await get_tree().process_frame


func _time_stage(link: SimLink, what: String, paused := false) -> void:
	link.set_paused(paused)
	await _wait(2.0)
	var before := _state(link)
	_forget()
	if _quick:
		get_viewport().get_texture().get_image().save_png("user://waves_%s.png" % what.left(1))
	await _wait(15.0)
	_say("waves %s: from %s to %s" % [what, before, _state(link)])
	_say_smoothness("waves " + what.left(1))
	link.set_paused(true)


func _state(link: SimLink) -> String:
	var now := link.snapshot()
	var walking: int = now.waves.enemies.filter(func(enemy: Dictionary) -> bool: return not enemy.at_pad).size()
	return "%s %d, step %d, %d of %d enemies walking" % [now.phase, now.fall, link.step(), walking, now.waves.enemies.size()]


func _say_smoothness(what: String) -> void:
	_say("%s: %s, %d draw calls, %d triangles" % [what, _smoothness(),
		Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
		Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME)])
	var scripts := _scripts.duplicate()
	scripts.sort()
	var godot := _godot_process.duplicate()
	godot.sort()
	_say("%s, scripts: all _process functions median %.2f ms, 99th percentile %.2f ms, slowest %.2f ms. Godot's TIME_PROCESS, the slowest of each second: median %.2f ms, slowest %.2f ms" % [what,
		scripts[scripts.size() / 2] / 1000.0, scripts[scripts.size() * 99 / 100] / 1000.0, scripts[-1] / 1000.0,
		godot[godot.size() / 2] * 1000.0, godot[-1] * 1000.0])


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
	_scripts.clear()
	_godot_process.clear()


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
