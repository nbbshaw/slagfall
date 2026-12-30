extends "screen_test.gd"
## Moving over the map by touch and mouse.


func test_touch_camera() -> void:
	var taps: Array[Vector3] = []
	var listen := func(point: Vector3) -> void: taps.append(point)
	_camera.ground_tapped.connect(listen)
	var from := Vector2(600, 300)
	var to := Vector2(700, 360)

	var grabbed := _camera.ground_at(from)
	await _touch(0, from, true)
	await _slide(0, to)
	_check(_camera.ground_at(to).distance_to(grabbed) < 0.05, "the ground stays under the finger")
	await _touch(0, to, false)
	_check(taps.is_empty(), "a drag is not a tap")

	var height := _camera.position.y
	await _touch(0, Vector2(600, 360), true)
	await _touch(1, Vector2(680, 360), true)
	var middle := _camera.ground_at(Vector2(640, 360))
	await _slide(0, Vector2(560, 360))
	await _slide(1, Vector2(720, 360))
	_check(_camera.position.y < height * 0.6, "spreading two fingers zooms in")
	_check(_camera.ground_at(Vector2(640, 360)).distance_to(middle) < 0.1, "a pinch zooms about its middle")
	await _touch(1, Vector2(720, 360), false)
	await _touch(0, Vector2(560, 360), false)
	_check(taps.is_empty(), "a pinch is not a tap")

	await _tap(from)
	_check(taps.size() == 1, "one touch is one tap, not %d" % taps.size())
	_check(screen.get_node("Ground/Marker").visible, "a tap marks the tile")

	await _touch(0, from, true)
	await _touch(0, _centre("Start"), false)
	var place := _camera.position
	await _slide(0, to)
	_check(_camera.position == place, "a drag that ends over a button still ends")

	await _touch(0, from, true)
	await _slide(0, to)
	place = _camera.position
	await _slide(0, _centre("Start"))
	_check(_camera.position != place, "a drag keeps going over a button")
	await _touch(0, _centre("Start"), false)

	_camera.look_at_ground(Vector3.ZERO)
	_camera.zoom_at(Vector2(640, 360), 100.0)
	await _tap(Vector2(20, 300))
	_check("outside the map" in _text("Notice"), "a tap outside the map is answered")
	_camera.zoom_at(Vector2(640, 360), 0.5)
	_camera.ground_tapped.disconnect(listen)


func test_mouse_camera() -> void:
	var height := _camera.position.y
	await _mouse_button(Vector2(640, 300), MOUSE_BUTTON_WHEEL_DOWN, true)
	_check(_camera.position.y > height, "the wheel zooms out")

	_camera.look_at_ground(Vector3(128, 0, 128))
	var marker: Node3D = screen.get_node("Ground/Marker")
	marker.hide()
	await _mouse_button(Vector2(640, 300), MOUSE_BUTTON_LEFT, true)
	await _mouse_button(Vector2(640, 300), MOUSE_BUTTON_WHEEL_UP, true)
	await _mouse_button(Vector2(640, 300), MOUSE_BUTTON_WHEEL_UP, false)
	_check(not marker.visible, "the wheel does not end a press")
	var place := _camera.position
	await _move_mouse(Vector2(700, 340))
	_check(_camera.position != place, "a drag goes on after the wheel turns")
	await _mouse_button(Vector2(700, 340), MOUSE_BUTTON_LEFT, false)
	place = _camera.position
	await _move_mouse(Vector2(640, 300))
	_check(_camera.position == place, "releasing the button ends the drag")

	_camera.look_at_ground(Vector3(-900, 0, 900))
	_check(_camera.ground_at(Vector2(640, 360)).distance_to(Vector3(0, 0, 256)) < 0.1, "the view stays on the map")


func test_corners_can_be_dragged_clear() -> void:
	var middle := tree.root.get_visible_rect().get_center()
	for corner: Vector2 in [Vector2.ZERO, _camera.bounds.end]:
		_camera.go_to(Vector3(128, 0, 128))
		for drag in 12:
			var way := (Vector2(128, 128) - corner).sign() * 200.0
			await _touch(0, middle - way / 2.0, true)
			await _slide(0, middle, way / 2.0)
			await _slide(0, middle + way / 2.0, way / 2.0)
			await _touch(0, middle + way / 2.0, false)
		var at := _camera.unproject_position(Vector3(corner.x, 0, corner.y))
		_check(at.distance_to(middle) < 2.0, "a corner of the map can be dragged to the middle of the screen")
	_camera.go_to(Vector3(128, 0, 128))
