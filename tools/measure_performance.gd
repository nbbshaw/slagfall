extends SceneTree
## Measures how heavy the game is on this computer. docs/performance.md explains the numbers.
##
##     godot --headless --path game --script ../tools/measure_performance.gd
##     godot --path game --script ../tools/measure_performance.gd
##
## Without a window it times the simulation and the map. With one, it counts what is drawn.
## Needs the Rust library, built with --release.

const SEED := 7
## Long enough for the first fall to land and be cleaned up.
const STEPS := 3000
const WALKER := "res://art/quaternius/walker.glb"
const WALKER_COUNTS: Array[int] = [1, 10, 100]


func _initialize() -> void:
	if not ClassDB.class_exists(SimLink.SIM_CLASS):
		printerr(SimLink.NO_SIM)
		quit(1)
		return
	var problem: String = (await _time_steps()) if DisplayServer.get_name() == "headless" else (await _count_drawing())
	if not problem.is_empty():
		printerr(problem)
	quit(0 if problem.is_empty() else 1)


## Times each part of one simulation step, while every crew keeps getting orders.
## Returns what went wrong, or nothing when it worked.
func _time_steps() -> String:
	var sim: Object = ClassDB.instantiate(SimLink.SIM_CLASS)
	var problem: String = sim.start(SEED)
	if not problem.is_empty():
		return problem
	var view := RegionView.new()
	root.add_child(view)
	await process_frame
	var first: Dictionary = sim.snapshot()
	var times: Dictionary[String, Array] = {
		"advance": [], "snapshot": [], "checksum": [], "show snapshot": [], "draw crews": [],
	}
	for count in STEPS:
		if count % 40 == 0:
			for crew: Dictionary in first.crews:
				var x: int = (count * 977 + crew.id * 3571) % int(first.map_size)
				var y: int = (count * 1511 + crew.id * 2237) % int(first.map_size)
				sim.send({"type": "move_crew", "step": sim.step(), "crew": crew.id, "x": x, "y": y})
		var marks: Array[int] = [Time.get_ticks_usec()]
		sim.advance(1)
		marks.append(Time.get_ticks_usec())
		var snapshot: Dictionary = sim.snapshot()
		marks.append(Time.get_ticks_usec())
		sim.checksum()
		marks.append(Time.get_ticks_usec())
		view.show_snapshot(snapshot, sim.steps_per_second())
		marks.append(Time.get_ticks_usec())
		view.draw(0.5)
		marks.append(Time.get_ticks_usec())
		for part in times.size():
			times.values()[part].append(marks[part + 1] - marks[part])
		if count % 200 == 0:
			await process_frame  # Lets removed shapes go.
	print("Microseconds for each step, with %d crews:" % first.crews.size())
	for part in times:
		var sorted := times[part]
		sorted.sort()
		print("  %-14s usual %5d, slowest 1 in 100 %5d" % [part, sorted[STEPS / 2], sorted[STEPS * 99 / 100]])
	return ""


## Returns what went wrong, or nothing when it worked.
func _count_drawing() -> String:
	var main: Node3D = load("res://scenes/region/region_screen.tscn").instantiate()
	root.add_child(main)
	await process_frame
	var link: SimLink = main.get_node("SimLink")
	var problem := link.start(SEED)
	if not problem.is_empty():
		return problem
	link.set_paused(true)
	print("Drawn by %s, %s renderer:" % [
		RenderingServer.get_video_adapter_name(), RenderingServer.get_current_rendering_method()])
	await _print_drawing("calm")
	while link.snapshot().phase != "warning":
		link._sim.advance(1)
	link.advanced.emit(link.step())
	await _print_drawing("warning")
	# Nobody gives orders, so all the metal stays and the map gets as full as it can.
	while link.snapshot().outcome == null:
		link._report(link._sim.advance(1))
		link.advanced.emit(link.step())
		if link.step() % 200 == 0:
			await process_frame
	await create_timer(1.5).timeout  # Until every burst and message is gone.
	await _print_drawing("end of the run")

	main.get_node("RegionView").hide()
	main.get_node("Ground").hide()
	await _print_drawing("controls alone")
	var middle := Vector3(128, 0, 128)
	var camera: MapCamera = main.get_node("MapCamera")
	camera.look_at_ground(middle)
	var walker: PackedScene = load(WALKER)
	var made := 0
	for wanted in WALKER_COUNTS:
		while made < wanted:
			var drawn: Node3D = walker.instantiate()
			drawn.position = middle + Vector3(made % 10 - 4.5, 0, made / 10 - 4.5) * 4.0
			main.add_child(drawn)
			made += 1
		await _print_drawing("controls and %d walkers" % wanted)
	return ""


func _print_drawing(what: String) -> void:
	for frame in 4:
		await process_frame
	print("  %-27s %4d draw calls, %7d triangles, %3d MB of video memory" % [
		what,
		Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME),
		Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME),
		Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED) / 1e6,
	])
