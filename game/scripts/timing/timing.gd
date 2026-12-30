extends Node
## Times the real planet and the screens on this device, by itself. For one test build only: this
## branch is never merged. Every result is a line in Godot's log that starts with TIMING.

const SEED := "1"
const RUN_SEED := 1
const WARM_UP_SECONDS := 3.0

## Shorter waits, to try the script itself: pass `-- quick`.
var _quick := "quick" in OS.get_cmdline_user_args()
var _still := 1.0 if _quick else 20.0
var _memory_wait := 0.5 if _quick else 10.0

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
	_say("done")
	if _quick:
		get_tree().quit()
	_note.text = "Finished. You can close the game."


func _process(_delta: float) -> void:
	var now := Time.get_ticks_usec()
	if _last > 0:
		_frames.append(now - _last)
		_gpu.append(RenderingServer.viewport_get_measured_render_time_gpu(get_viewport().get_viewport_rid()))
	_last = now


func _measure() -> void:
	_say("version %s, planet seed %s, run seed %d, %s, %s, %s renderer, screen %s at %.0f Hz, limit %d" % [
		ProjectSettings.get_setting("application/config/version", "unknown"), SEED, RUN_SEED, OS.get_model_name(),
		RenderingServer.get_video_adapter_name(), RenderingServer.get_current_rendering_method(),
		DisplayServer.window_get_size(), DisplayServer.screen_get_refresh_rate(), Engine.max_fps])
	await _wait(WARM_UP_SECONDS)
	await _memory("empty")
	await _time_globe()
	var stages: Array[Array] = [
		["land off", false, false], ["land on", true, false], ["land and models on", true, true],
	]
	for i in stages.size():
		await _time_region("stage %d, %s" % [i + 1, stages[i][0]], stages[i][1], stages[i][2])
	stages.reverse()
	for i in stages.size():
		await _time_region("stage %d, %s" % [i + 1 + stages.size(), stages[i][0]], stages[i][1], stages[i][2])
	await _time_region("whole fall, land and models on", true, true, true)
	await _time_sound()
	await _time_resolutions()
	await _memory("after the last stage")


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


## The region screen in its second warning, with metal and craters from the first fall and new
## landing zones. It stands still, unless `play` lets the fall come.
func _time_region(what: String, land: bool, models: bool, play := false) -> void:
	var screen := await _open_region(what, land, models)
	if not play:
		await _record(what, _still)
	else:
		var link: SimLink = screen.get_node("SimLink")
		_forget()
		link.set_paused(false)
		var end := Time.get_ticks_msec() + 120_000
		while link.snapshot().phase in ["warning", "fall"] and link.snapshot().outcome == null and Time.get_ticks_msec() < end:
			await get_tree().process_frame
		await _wait(2.0)
		_say("%s: until %s at step %d, %s" % [what, link.snapshot().phase, link.step(), _smoothness()])
	await _close(screen)


## Processor use of the paused screen at 15 frames a second, with every sound and with none.
func _time_sound() -> void:
	var screen := await _open_region("sound", false, false)
	Engine.max_fps = 15
	await _wait(WARM_UP_SECONDS)
	await _check_processor("paused, 15 frames a second, with sound, %d sounds playing" % _playing().size())
	for player in _playing():
		player.stop()
	await _wait(1.0)
	await _check_processor("paused, 15 frames a second, sound stopped, %d sounds playing" % _playing().size())
	Engine.max_fps = 60
	await _close(screen)


func _check_processor(what: String) -> void:
	_say("processor check begins: %s, %.0f s" % [what, _still])
	await _wait(_still)
	_say("processor check ends: %d sounds playing" % _playing().size())


func _playing() -> Array[Node]:
	var out: Array[Node] = []
	for kind: String in ["AudioStreamPlayer", "AudioStreamPlayer2D", "AudioStreamPlayer3D"]:
		out.append_array(get_tree().root.find_children("*", kind, true, false).filter(
				func(player: Node) -> bool: return player.playing))
	return out


## The map drawn with fewer pixels. The last one repeats the first, to show whether the phone
## changed its speed in between.
func _time_resolutions() -> void:
	var screen := await _open_region("resolution", true, false)
	for scale: float in [1.0, 0.75, 0.6, 1.0]:
		get_viewport().scaling_3d_scale = scale
		await _wait(1.0)
		await _record("map resolution %.2f, land on" % scale, minf(_still, 15.0))
		await _memory("map resolution %.2f" % scale)
	get_viewport().scaling_3d_scale = 1.0
	await _close(screen)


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
