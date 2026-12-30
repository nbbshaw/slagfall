extends Node
## Times the real planet and the screens on this device, by itself. For one test build only: this
## branch is never merged. Every result is a line in Godot's log that starts with TIMING.

const SEED := "1"
const RUN_SEED := 1
const LAND_ROUNDS := 5
const WARM_UP_SECONDS := 2.0

## Shorter waits, to try the script itself: pass `-- quick`.
var _quick := "quick" in OS.get_cmdline_user_args()
var _still := 1.0 if _quick else 20.0
var _memory_wait := 0.5 if _quick else 10.0
var _paused_wait := 1.0 if _quick else 30.0

var _frames: Array[int] = []
var _gpu: Array[float] = []
var _last := 0
var _note := Label.new()


func _ready() -> void:
	process_priority = -1000
	Engine.max_fps = 0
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
	_say("version %s, land generator 7, planet seed %s, run seed %d, %s, %s, %s renderer, screen %s at %.0f Hz" % [
		ProjectSettings.get_setting("application/config/version", "unknown"), SEED, RUN_SEED, OS.get_model_name(),
		RenderingServer.get_video_adapter_name(), RenderingServer.get_current_rendering_method(),
		DisplayServer.window_get_size(), DisplayServer.screen_get_refresh_rate()])
	await _wait(WARM_UP_SECONDS)
	await _memory("empty")
	if not "region" in OS.get_cmdline_user_args():
		await _time_planets()
		await _time_globe()
	await _time_region("land off", false, false)
	await _time_region("land on", true, false)
	await _time_region("land and models on", true, true)


## Times the land alone, from the request until the finished arrays are in Godot.
func _time_planets() -> void:
	for size: int in [1, 2, 3, 4]:
		var planet: Object = ClassDB.instantiate(&"SlagfallPlanet")
		var times: Array[int] = []
		for i in LAND_ROUNDS:
			times.append(await _until_done(planet, planet.start.bind(SEED, size)))
		_say("globe size %d, %d regions: %s" % [size, planet.facts().regions.size(), _spread(times)])
	var planet: Object = ClassDB.instantiate(&"SlagfallPlanet")
	await _until_done(planet, planet.start.bind(SEED, 4))
	for kind: int in _one_of_each_kind(planet.facts()):
		var region: int = _one_of_each_kind(planet.facts())[kind]
		var whole: Array[int] = []
		var bare: Array[int] = []
		for i in LAND_ROUNDS:
			whole.append(await _until_done(planet, planet.start_region.bind(region)))
			bare.append(planet.time_bare_region(region))
			await get_tree().process_frame
		_say("size 4, %s, region %d, with scenery: %s" % [_kind_name(kind), region, _spread(whole)])
		_say("size 4, %s, region %d, bare: %s" % [_kind_name(kind), region, _spread(bare)])


## Microseconds from the request to the result. Looks far more often than once a frame.
func _until_done(planet: Object, request: Callable) -> int:
	await get_tree().process_frame
	var start := Time.get_ticks_usec()
	request.call()
	while planet.poll().is_empty():
		OS.delay_usec(50)
	return Time.get_ticks_usec() - start


func _time_globe() -> void:
	var screen: GlobeScreen = load("res://scenes/globe/globe_screen.tscn").instantiate()
	screen.planet_seed = SEED
	screen.planet_size = 4
	add_child(screen)
	await screen._link.globe_ready
	await _wait(WARM_UP_SECONDS)
	await _record("globe, still", _still)
	await _memory("globe")
	var landed := [0]
	screen._link.land_ready.connect(func(_land: Dictionary) -> void: landed[0] = Time.get_ticks_usec())
	var regions := _one_of_each_kind(screen._link.facts)
	# The second round shows what only the first use of something costs.
	for visit: String in ["first", "second"]:
		for kind: int in regions:
			screen.choose(regions[kind])
			await _wait(1.5)
			landed[0] = 0
			_forget()
			var start := Time.get_ticks_usec()
			screen.open_region(regions[kind])
			while screen.mode != GlobeScreen.Mode.REGION:
				await get_tree().process_frame
			var seconds := (Time.get_ticks_usec() - start) / 1e6
			var land_ms: float = (landed[0] - start) / 1000.0
			var in_time := land_ms / 1000.0 < GlobeScreen.WAIT_AT * GlobeScreen.ZOOM_SECONDS
			_say("zoom to %s, %s time: %.2f s, land after %.0f ms, %s, %s" % [
				_kind_name(kind), visit, seconds, land_ms, "in time" if in_time else "THE CAMERA WAITED", _smoothness()])
			await _wait(1.0)
			screen.leave_region()
			while screen.mode != GlobeScreen.Mode.GLOBE:
				await get_tree().process_frame
			await _wait(0.3)
	screen.queue_free()
	await _wait(1.0)


## The region screen in its second warning, with metal and craters from the first fall and new
## landing zones.
func _time_region(what: String, land: bool, models: bool) -> void:
	Looks.land = land
	Looks.models = models
	var screen: RegionScreen = load("res://scenes/region/region_screen.tscn").instantiate()
	add_child(screen)
	await get_tree().process_frame
	var link: SimLink = screen.get_node("SimLink")
	var start := Time.get_ticks_usec()
	var problem := link.start(RUN_SEED)
	if not problem.is_empty():
		_say("FAILED: %s: %s" % [what, problem])
		return
	_say("region screen, %s: the run started in %.1f ms" % [what, (Time.get_ticks_usec() - start) / 1000.0])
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
	# The time that the crews and zones need to be drawn, and until every message is gone.
	await _wait(WARM_UP_SECONDS)
	var now := link.snapshot()
	_say("region screen, %s: step %d, fall %s, %s" % [what, link.step(), now.get("fall"), ", ".join(
			now.keys().filter(func(key: String) -> bool: return now[key] is Array).map(
			func(key: String) -> String: return "%d %s" % [now[key].size(), key]))])
	var camera: MapCamera = screen.get_node("MapCamera")
	await _record("region screen, %s, usual distance" % what, _still)
	await _memory("region screen, %s" % what)
	camera.zoom_at(get_viewport().get_visible_rect().size / 2.0, 0.01)
	await _wait(1.0)
	await _record("region screen, %s, zoomed in" % what, _still)
	if not land:
		for limit: int in [60, 15]:
			Engine.max_fps = limit
			_say("processor check begins: paused, %d frames a second, %.0f s" % [limit, _paused_wait])
			await _wait(_paused_wait)
			_say("processor check ends")
		Engine.max_fps = 0
	screen.queue_free()
	await _wait(1.0)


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
	var slow := frames.filter(func(length: int) -> bool: return length > 33_000).size()
	return "%d frames, median %.1f ms, 99th percentile %.1f ms, slowest %.1f ms, %d over 33 ms, GPU median %.2f ms, GPU slowest %.2f ms" % [
		frames.size(), frames[frames.size() / 2] / 1000.0, frames[frames.size() * 99 / 100] / 1000.0,
		frames[-1] / 1000.0, slow, gpu[gpu.size() / 2], gpu[-1]]


func _spread(times: Array[int]) -> String:
	var sorted := times.duplicate()
	sorted.sort()
	return "first %.1f ms, median %.1f ms, slowest %.1f ms of %d" % [
		times[0] / 1000.0, sorted[sorted.size() / 2] / 1000.0, sorted[-1] / 1000.0, times.size()]


## The first region of each kind of land, by kind.
func _one_of_each_kind(facts: Dictionary) -> Dictionary[int, int]:
	var out: Dictionary[int, int] = {}
	for region: Dictionary in facts.regions:
		if not out.has(region.kind):
			out[region.kind] = region.index
	return out


func _kind_name(kind: int) -> String:
	return GlobeHud.KINDS[kind].get_slice(".", 2)


func _wait(seconds: float) -> void:
	await get_tree().create_timer(seconds).timeout


func _say(what: String) -> void:
	print("TIMING ", what)
