extends "screen_test.gd"
## Arrows to landing zones outside the view.

const SIZES: Array[Vector2i] = [Vector2i(360, 640), Vector2i(640, 360)]
## Around the middle of the map: left, right, far and near.
const SIDES := {Vector2.LEFT: Vector2i(1000, 8192), Vector2.RIGHT: Vector2i(15000, 8192),
		Vector2.UP: Vector2i(8192, 1000), Vector2.DOWN: Vector2i(8192, 15500)}


## Measures the plain look, whatever the game uses.
func open_game() -> void:
	Looks.models = false
	Looks.land = false
	await super()


func test_points_to_zones_outside_the_view() -> void:
	tree.root.size = Vector2i(640, 360)
	for way: Vector2 in SIDES:
		await _show_zones([Vector2i(8192, 8192), SIDES[way]])
		_check(_arrows().size() == 1, "one arrow for the zone %s, and none for the one in view: %d" % [way, _arrows().size()])
		if _arrows().size() == 1:
			_check(_arrows()[0]._way.dot(way) > 0.9, "it points %s, not %s" % [way, _arrows()[0]._way])


func test_one_arrow_for_each_direction() -> void:
	tree.root.size = Vector2i(640, 360)
	await _show_zones([Vector2i(15000, 8000), Vector2i(14000, 8192), Vector2i(1000, 8192)])
	var many := _arrows().map(func(arrow: Control) -> int: return arrow._many)
	many.sort()
	_check(many == [1, 2], "zones that lie the same way share an arrow: %s" % [many])
	for arrow: Control in _arrows():
		if arrow._many == 2:
			_check("2 pieces" in arrow.tooltip_text, "it says how many: " + arrow.tooltip_text)
			_check(arrow.place.distance_to(Ground.to_world(14000, 8192)) < 1.0, "it leads to the nearest")


func test_pressing_one_shows_the_zone() -> void:
	await _show_zones([SIDES[Vector2.RIGHT]])
	_camera.zoom_at(Vector2(tree.root.size) / 2.0, 1.1)
	await tree.process_frame
	await tree.process_frame
	var zoom := _camera.distance()
	_check(_arrows().size() == 1, "there is an arrow")
	orders.toggle_crew(1)
	await tree.process_frame
	await tree.process_frame
	await _tap(_arrows()[0].get_global_rect().get_center())
	await tree.process_frame
	await tree.process_frame
	_check(tree.root.get_visible_rect().has_point(_camera.unproject_position(view._zones[1].global_position)), "the zone is in view")
	_check(is_equal_approx(_camera.distance(), zoom), "from as far as before")
	_check(_arrows().is_empty(), "the arrow goes")
	_check(_sim._sim.command.is_empty(), "the chosen crew gets no order from it")


func test_stays_clear_of_panels() -> void:
	for text_size: float in [1.0, 2.0]:
		TextSize.apply(tree, text_size)
		for size in SIZES:
			tree.root.size = size
			var seen := 0
			for way: Vector2 in SIDES:
				await _show_zones([SIDES[way]])
				orders.toggle_crew(1)
				for i in 3:
					await tree.process_frame
				for arrow: Control in _arrows():
					seen += 1
					var rect := arrow.get_global_rect()
					_check(hud.safe_part().encloses(rect), "%s at %s: inside the safe part" % [way, size])
					_check(rect.size.x >= 48.0, "large enough for a finger")
					for side: Vector2 in [Vector2.ZERO, Vector2.LEFT, Vector2.RIGHT, Vector2.UP, Vector2.DOWN]:
						await _move_mouse(rect.get_center() + side * (rect.size.x / 2.0 - 3.0))
						var hit := tree.root.gui_get_hovered_control()
						_check(hit == arrow, "%s at %s, text %s: a finger at its %s side reaches it, not %s" % [way, size, text_size, side, hit])
					for part: Rect2 in hud.covers():
						_check(not part.intersects(rect), "%s at %s, text %s: %s is clear of %s" % [way, size, text_size, rect, part])
				orders.clear()
			_check(seen == SIDES.size() or text_size > 1.0, "every side has its arrow at %s: %d" % [size, seen])


func test_keeps_off_the_outpost() -> void:
	tree.root.size = Vector2i(360, 640)
	TextSize.apply(tree, 2.0)
	for way: Vector2 in SIDES:
		await _show_zones([SIDES[way]])
		for y: int in [4000, 7000, 10000, 13000]:
			_camera.look_at_ground(Ground.to_world(8192, y))
			for i in 3:
				await tree.process_frame
			var middle := _camera.unproject_position(view._pad.global_position)
			for arrow: Control in _arrows():
				_check(not arrow.get_global_rect().has_point(middle), "%s from %d: the outpost can be tapped" % [way, y])


func test_rests_while_nothing_moves() -> void:
	TextSize.apply(tree, 1.0)
	await _show_zones([SIDES[Vector2.RIGHT]])
	var drawn := [0]
	_arrows()[0].draw.connect(func() -> void: drawn[0] += 1)
	for i in 10:
		await tree.process_frame
	_check(drawn[0] == 0, "an arrow is not drawn again while the map stands still: %d" % drawn[0])
	_camera.look_at_ground(Ground.to_world(8192, 7000))
	await _draw()
	_check(drawn[0] > 0, "it is once the map moves")


func test_words_on_the_map_keep_clear() -> void:
	tree.root.size = Vector2i(360, 640)
	await _show_zones([SIDES[Vector2.RIGHT]])
	var rect: Rect2 = _arrows()[0].get_global_rect()
	_check(rect in hud.pointers.covers(), "the map knows where the arrow is")
	hud.visible = false
	_check(hud.pointers.covers().is_empty(), "and that it is gone with the panels")
	hud.visible = true


## A run in its warning, seen from the middle of the map.
func _show_zones(places: Array) -> void:
	var sim := _new_paused_run()
	sim.state.phase = "warning"
	sim.state.zones = []
	for place: Vector2i in places:
		sim.state.zones.append({"zone": sim.state.zones.size() + 1, "x": place.x, "y": place.y, "radius": 768,
				"likely_size": 1, "blast_radius": 512})
	_sim.advanced.emit(sim.steps)
	_camera.go_to(Ground.to_world(8192, 8192))
	# Close enough for the sides of the map to be out of view on every screen.
	_camera.zoom_at(Vector2(tree.root.size) / 2.0, 0.4)
	_camera.look_at_ground(Ground.to_world(8192, 8192))
	await _draw()


## Lets the map draw a move that no finger made. Without input, a pause on a busy machine could
## already be long enough for the map to rest.
func _draw() -> void:
	for i in 3:
		(_main.frame_saver as FrameSaver).wake()
		await tree.process_frame


func _arrows() -> Array:
	return hud.pointers._arrows.filter(func(arrow: Control) -> bool: return arrow.is_visible_in_tree())
