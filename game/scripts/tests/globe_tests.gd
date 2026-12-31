extends SceneTree
## Plays the globe screen with real input events, on real planets and on a stand-in that fails.
## Run: godot --headless --path game --script res://scripts/tests/globe_tests.gd

const SCREEN := "res://scenes/globe/globe_screen.tscn"
const TIME_LIMIT := 60.0
const MIDDLE := Vector2(640, 360)

var _failed := 0
var _reached_end := false
var _errors := ErrorCounter.new()
var _screen: GlobeScreen
var _opened: Array[Dictionary] = []


## A planet whose work fails, or never ends.
class StuckPlanet:
	extends RefCounted
	var real: Object = ClassDB.instantiate(&"SlagfallPlanet")
	var answer := {}
	func start(planet_seed: String, size: int) -> String: return real.start(planet_seed, size)
	func facts() -> Dictionary: return real.facts()
	func region_towards(direction: Vector3) -> int: return real.region_towards(direction)
	func region_frame(region: int) -> Transform3D: return real.region_frame(region)
	func start_region(_region: int) -> bool: return true
	func poll() -> Dictionary:
		var now := answer
		answer = {}
		return now


## Counts script errors anywhere in the game while the tests run.
class ErrorCounter:
	extends Logger
	var count := 0
	func _log_error(_function: String, _file: String, _line: int, _code: String, _rationale: String,
			_editor_notify: bool, error_type: int, _backtraces: Array[ScriptBacktrace]) -> void:
		if error_type == ERROR_TYPE_SCRIPT:
			count += 1


func _initialize() -> void:
	create_timer(TIME_LIMIT).timeout.connect(_give_up)
	OS.add_logger(_errors)
	# The window only accepts a size once it is running.
	await process_frame
	root.size = Vector2i(1280, 720)
	var tests: Array[Callable] = [
		_test_texts, _test_small_screens, _test_clear_of_cameras_and_corners, _test_choosing, _test_list,
		_test_zoom_is_smooth, _test_turning_back, _test_leaving_outwards,
		_test_buttons_do_it_all, _test_keys, _test_far_side_is_hidden, _test_shaders_are_prepared,
		_test_one_shader_at_a_time, _test_opening_a_region_early,
		_test_reduced_motion, _test_failures, _test_no_library,
	]
	for test in tests:
		_reached_end = false
		await test.call()
		# A script error stops a test early without any other sign.
		_check(_reached_end, "%s ran to its end" % test.get_method())
		if _screen != null:
			_screen.queue_free()
			_screen = null
	_check(_errors.count == 0, "no script errors, not %d" % _errors.count)
	print("Failed checks: %d" % _failed)
	quit(1 if _failed else 0)


func _test_texts() -> void:
	await _open(1)
	var source := FileAccess.get_file_as_string("res://../crates/planet/src/planet.rs")
	var kinds := source.get_slice("pub enum RegionKind {", 1).get_slice("\n}", 0)
	var numbers := RegEx.create_from_string("(?m)^    \\w+ = (\\d+),").search_all(kinds).size()
	_check(numbers == GlobeHud.KINDS.size(), "every kind of region has a name")
	var names := FileAccess.get_file_as_string("res://text/planets.csv").count("\nplanets.name.")
	_check(names == GlobeHud.NAMES, "every planet name is used")
	var numbers_of_names := ["1", "24", "25", "0", "-1", "9223372036854775807"].map(GlobeHud.name_key)
	_check(numbers_of_names == [1, 24, 1, 24, 23, 7].map(func(number: int) -> String: return "planets.name.%d" % number),
			"each planet keeps its name, whatever its number: %s" % [numbers_of_names])
	var hud := _screen._hud
	_check(hud._title.text == "Long Vigil" and hud._about.text.begins_with("Planet 1\n"), "the planet's name comes first, then its number")
	for key: String in GlobeHud.KINDS + ["globe.kind.unknown"] as Array[String]:
		_check(TranslationServer.translate(key) != key, "%s has a text" % key)
	for button: Button in _screen.find_children("*", "Button", true, false):
		_check(not tr(button.text).begins_with("globe."), "%s shows its text" % button.name)
		_check(button.focus_mode != Control.FOCUS_NONE, "%s can take focus" % button.name)
		_check(not button.visible or button.size.y >= 48.0, "%s is large enough to touch" % button.name)
	_check(Main.SCREENS[&"globe"] == SCREEN, "the game knows the screen")
	_reached_end = true


func _test_small_screens() -> void:
	await _open(2)
	for size: Vector2i in [Vector2i(360, 640), Vector2i(640, 360)]:
		for text_size: float in [1.0, 2.0]:
			root.size = size
			TextSize.apply(self, text_size)
			await _check_all_panels(Rect2(), "%s, text %s" % [size, text_size])
	TextSize.apply(self, 1.0)
	root.size = Vector2i(1280, 720)
	await _frames(2)
	_reached_end = true


## A phone with a camera at one edge and rounded corners: nothing lies under either.
func _test_clear_of_cameras_and_corners() -> void:
	await _open(2)
	var area: SafeArea = _screen.get_node("Hud/SafeArea")
	area.on_phone = true
	for size: Vector2i in [Vector2i(400, 890), Vector2i(890, 400), Vector2i(360, 640), Vector2i(640, 360)]:
		var tall := size.y > size.x
		var camera := Rect2i(0, 0, size.x, 45) if tall else Rect2i(0, 0, 45, size.y)
		var clear := Rect2i(Vector2i.ZERO, size).grow_side(SIDE_TOP if tall else SIDE_LEFT, -45)
		area.clear_part = func() -> Rect2i: return clear
		root.size = size
		area._fit_screen()
		for text_size: float in [1.0, 2.0]:
			TextSize.apply(self, text_size)
			await _check_all_panels(Rect2(camera), "phone %s, text %s" % [size, text_size])
	TextSize.apply(self, 1.0)
	root.size = Vector2i(1280, 720)
	await _frames(2)
	_reached_end = true


## Opens everything the screen can show, in every combination.
func _check_all_panels(camera: Rect2, where: String) -> void:
	var landing: int = _screen._link.facts.landing_region
	for region: int in [-1, landing]:
		for status: String in ["", "globe.status.no_land"]:
			for list: bool in [false, true]:
				_button("ShowList").button_pressed = list
				_screen._hud.show_region(region)
				_screen._hud.show_place(true)
				_screen._hud.show_status(status)
				await _frames(4)
				_check_fits("%s, region %d, '%s', list %s" % [where, region, status, list])
				_check_clear(camera, where)
	_screen._hud.show_place(false)
	await _frames(4)
	_check_fits("%s, over a region" % where)
	_check_clear(camera, where)


func _check_clear(camera: Rect2, where: String) -> void:
	if not camera.has_area():
		return
	var straight := root.get_visible_rect().grow(-SafeArea.CORNER)
	for part: Control in _screen.find_children("*", "Control", true, false):
		var in_list := _screen.find_child("Regions", true, false).is_ancestor_of(part)
		if not part.is_visible_in_tree() or in_list or not (part is Button or part is PanelContainer):
			continue
		var rect := part.get_global_rect()
		_check(not rect.intersects(camera), "%s is clear of the camera (%s)" % [part.name, where])
		for corner: Vector2 in [rect.position, rect.end, Vector2(rect.position.x, rect.end.y), Vector2(rect.end.x, rect.position.y)]:
			# Distance from the part of the screen where edges are straight.
			var off := (corner - corner.clamp(straight.position, straight.end)).length()
			_check(off <= SafeArea.CORNER, "%s is clear of the rounded corners (%s)" % [part.name, where])


## Every text and button is on the screen, or can be scrolled there.
func _check_fits(where: String) -> void:
	var on_screen := root.get_visible_rect()
	var scrolled: Array[Node] = _screen.find_children("*", "ScrollContainer", true, false)
	for part: Control in _screen.find_children("*", "Control", true, false):
		if not part.is_visible_in_tree() or not (part is Button or part is Label):
			continue
		var place := part.get_global_rect()
		_check(place.size.x > 40.0, "%s has room for its text (%s)" % [part.name, where])
		for scroll: ScrollContainer in scrolled:
			if scroll.is_ancestor_of(part):
				var window := scroll.get_global_rect()
				_check(on_screen.encloses(window) and window.size.y >= 48.0, "the panel around %s is on the screen (%s)" % [part.name, where])
				_check(place.position.x >= window.position.x and place.end.x <= window.end.x, "%s is not cut off (%s)" % [part.name, where])
				_check(place.end.y <= scroll.get_child(0).get_global_rect().end.y + 0.5, "%s can be scrolled to (%s)" % [part.name, where])
				place = window
		_check(on_screen.encloses(place), "%s is on the screen (%s)" % [part.name, where])
	var info := (_screen.find_child("Info", true, false) as Control).get_global_rect()
	var buttons := (_screen.find_child("Buttons", true, false) as Control).get_global_rect()
	var list: Control = _screen.find_child("List", true, false)
	_check(not info.intersects(buttons), "the text and the buttons do not overlap (%s)" % where)
	_check(not list.visible or not (list.get_global_rect().intersects(info) or list.get_global_rect().intersects(buttons)),
			"the list overlaps nothing (%s)" % where)


func _test_choosing() -> void:
	await _open(2)
	var landing: int = _screen._link.facts.landing_region
	_check(_button("Enter").disabled, "there is nowhere to go before choosing")
	await _tap(MIDDLE)
	_check(_screen._chosen == landing, "the globe starts over the landing region, and a tap chooses it")
	_check(_text("Title").contains(str(landing + 1)), "its name is shown")
	_check(_text("About").contains(tr("globe.first_landing")), "and that the player lands there")
	_check(not _button("Enter").disabled, "and it can be entered")

	await _tap(Vector2(5, 300))
	_check(_screen._chosen == landing, "a tap on the sky changes nothing")
	_check(_screen.mode == GlobeScreen.Mode.GLOBE, "and opens nothing")

	var before := _screen._globe_camera.position
	await _touch(MIDDLE, true)
	await _slide(MIDDLE + Vector2(200, 0))
	await _touch(MIDDLE + Vector2(200, 0), false)
	_check(_screen._globe_camera.position.distance_to(before) > 50.0, "a drag turns the globe")
	_check(_screen._chosen == landing, "and chooses nothing")
	await _tap(MIDDLE)
	var other := _screen._chosen
	_check(other != landing, "another region is in the middle now")
	await _frames(120)
	var above: Vector3 = _screen._link.region_frame(other).basis.y
	_check(_screen._globe_camera.position.normalized().angle_to(above) < 0.02, "the globe turns to what was chosen")

	await _tap(MIDDLE)
	_check(_screen.mode == GlobeScreen.Mode.ZOOMING, "a second tap goes there")
	await _arrive()
	_check(_opened.size() == 1 and _opened[0].index == other, "and says so on arrival")
	_check(_opened[0].seed == "1" and _opened[0].size == 2, "with the planet it is on")
	_reached_end = true


func _test_list() -> void:
	await _open(3)
	_check(not _screen._hud._list.visible, "the list starts closed")
	await _press("ShowList")
	_check(_screen._hud._list.visible, "a button opens it")
	var rows := _screen._hud._rows
	_check(rows.size() == 54, "it has every region")
	_check(rows[53].text.contains("54"), "each one says which it is")
	rows[53].pressed.emit()
	_check(_screen._chosen == 53 and rows[53].button_pressed, "it chooses like a tap")
	rows[7].pressed.emit()
	_check(rows[7].button_pressed and not rows[53].button_pressed, "only one is chosen")
	_check(_screen._hud._enter.disabled == false, "and the button can take you there")
	_reached_end = true


## The camera may not jump, not even where the map camera takes over.
func _test_zoom_is_smooth() -> void:
	for size: int in [1, 4]:
		await _open(size)
		_screen.open_region(_screen._link.facts.landing_region)
		var last := _eye()
		var steepest := 0.0
		var step := 0.0
		while _screen.mode == GlobeScreen.Mode.ZOOMING:
			# Even steps of time, so that a slow computer changes nothing.
			_screen._process(1.0 / 60.0)
			await process_frame
			var now := _eye()
			# Relative to the height, because far away the same step looks smaller.
			step = last.origin.distance_to(now.origin) / _screen._region_camera.distance()
			steepest = maxf(steepest, last.basis.get_rotation_quaternion().angle_to(now.basis.get_rotation_quaternion()))
			last = now
		_check(step < 0.02, "size %d hands over without a jump, not %.3f" % [size, step])
		_check(steepest < 0.1, "size %d never turns suddenly, not %.3f" % [size, steepest])
		var pad: Vector3 = _screen._region_camera.target()
		_check(_screen._region_camera.position.distance_to(pad) - _screen._region_camera.distance() < 0.01, "size %d ends over the landing site" % size)
		_check(_screen.get_viewport().get_camera_3d() == _screen._region_camera, "size %d ends with the map camera" % size)

		var corner: Vector3 = _screen._view._land.global_transform.origin
		_check(Vector2(corner.x, corner.z).length() < 0.05, "size %d has the region's corner at the origin" % size)
		_check(absf(corner.y + _screen._ground_height) < 0.05, "size %d has the landing site at height 0" % size)
		_check(_screen._view._land.global_basis.is_equal_approx(Basis.IDENTITY), "size %d has a level map" % size)
		_check(not _screen._view._faces.any(func(face: Node3D) -> bool: return face.visible), "size %d hides the globe under the map" % size)
		_screen.queue_free()
		_screen = null
		await process_frame
	_reached_end = true


func _test_turning_back() -> void:
	await _open(2)
	_screen.open_region(3)
	await _frames(10)
	var halfway := _eye()
	_screen.leave_region()
	_check(halfway.origin.distance_to(_eye().origin) < 0.01, "turning back halfway does not jump")
	await _until(GlobeScreen.Mode.GLOBE)
	_check(_opened.is_empty(), "a region that was not reached was not opened")
	_check(not _screen._view.has_land(), "its land is gone")
	_check(_screen._chosen == 3, "it is still chosen")
	await _frames(5)
	_check(_screen.mode == GlobeScreen.Mode.GLOBE, "land that arrives late opens nothing")
	_screen.open_region(4)
	await _arrive()
	_check(_opened.size() == 1 and _opened[0].index == 4, "another region can be opened")
	var on_map := _eye()
	_screen.leave_region()
	_check(on_map.origin.distance_to(_eye().origin) < 0.5, "leaving does not jump")
	_reached_end = true


func _test_leaving_outwards() -> void:
	await _open(2)
	_screen.open_region(0)
	await _arrive()
	for i in 4:
		await _wheel(MOUSE_BUTTON_WHEEL_DOWN)
	_check(_screen.mode == GlobeScreen.Mode.REGION, "moving out a little stays on the map")
	for i in 8:
		await _wheel(MOUSE_BUTTON_WHEEL_DOWN)
	_check(_screen.mode != GlobeScreen.Mode.REGION, "moving out further goes back to the globe")
	await _until(GlobeScreen.Mode.GLOBE)
	for i in 30:
		if _screen.mode == GlobeScreen.Mode.GLOBE:
			await _wheel(MOUSE_BUTTON_WHEEL_UP)
	_check(_screen.mode != GlobeScreen.Mode.GLOBE, "moving in far enough enters the region below")
	_check(_screen._region == 0, "which is the one we came from")
	_reached_end = true


## Everything that touch can do also works with buttons alone.
func _test_buttons_do_it_all() -> void:
	await _open(2)
	await _press("ShowList")
	_screen._hud._rows[9].pressed.emit()
	var high := _screen._globe_camera.altitude()
	await _press("Closer")
	_check(_screen._globe_camera.altitude() < high, "a button moves closer to the globe")
	await _press("Enter")
	await _arrive()
	_check(_opened[0].index == 9, "a button enters the region")
	_check(not _screen._hud._list.visible, "the list of regions is put away on the map")
	var distance := _screen._region_camera.distance()
	await _press("Further")
	_check(_screen._region_camera.distance() > distance, "a button moves away from the map")
	await _press("Leave")
	await _until(GlobeScreen.Mode.GLOBE)
	_check(_screen._hud._list.visible, "a button goes back, and the list is as it was")
	_reached_end = true


func _test_keys() -> void:
	await _open(2)
	var before := _screen._globe_camera.position
	Input.action_press(&"map_right")
	await _frames(20)
	Input.action_release(&"map_right")
	_check(_screen._globe_camera.position.distance_to(before) > 1.0, "keys turn the globe")
	_screen.open_region(1)
	await _arrive()
	var cancel := InputEventAction.new()
	cancel.action = &"cancel"
	cancel.pressed = true
	Input.parse_input_event(cancel)
	Input.flush_buffered_events()
	await process_frame
	_check(_screen.mode == GlobeScreen.Mode.ZOOMING, "a key goes back")
	_reached_end = true


## A shader that is not prepared before it comes into view freezes a phone for a second.
func _test_shaders_are_prepared() -> void:
	await _open(1)
	var view := _screen._view
	_check(view._rehearsals.all(func(part: Node3D) -> bool: return part.visible), "both are drawn once before the first zoom")
	for frame in GlobeView.REHEARSAL_FRAMES + 1:
		await process_frame
	_check(not view._rehearsals.any(func(part: Node3D) -> bool: return part.visible), "but not for long, because that slows a phone down")
	var fresh := GlobeView.new()
	root.add_child(fresh)
	_check(not fresh._rehearsals.any(func(part: Node3D) -> bool: return part.visible), "and hidden at first, or the game would wait for them")
	fresh.queue_free()
	_screen.open_region(0)
	await _arrive()
	var real: Array[MeshInstance3D] = [view._faces[0], view._land]
	_check(view._rehearsals.size() == real.size(), "the globe and the land are both prepared")
	for i in real.size():
		var rehearsal := view._rehearsals[i]
		_check(not rehearsal.visible, "rehearsal %d goes once the real land is there" % i)
		_check((rehearsal.mesh as ArrayMesh).surface_get_format(0) == (real[i].mesh as ArrayMesh).surface_get_format(0),
				"the points of rehearsal %d hold the same things" % i)
		_check((rehearsal.material_override as ShaderMaterial).shader == (real[i].material_override as ShaderMaterial).shader,
				"rehearsal %d has the same shader" % i)
	_reached_end = true


## A phone freezes for as long as all of them take together, if they come in one frame.
func _test_one_shader_at_a_time() -> void:
	GlobeView._seconds_to_prepare = 0.2
	_screen = load("res://scenes/globe/globe_screen.tscn").instantiate()
	_screen.planet_size = 1
	root.add_child(_screen)
	var view := _screen._view
	var most_made := 0
	var most_shown := 0
	var made := view._rehearsals.size()
	var shown := 0
	_check(made == 0, "nothing is prepared in the frame that opens the screen")
	var deadline := Time.get_ticks_msec() + 10_000
	while view._faces.is_empty() and Time.get_ticks_msec() < deadline:
		await process_frame
		var made_now := view._rehearsals.size() + int(view._landing_mark.mesh != null)
		var shown_now := view._rehearsals.filter(func(part: Node3D) -> bool: return part.visible).size()
		most_made = maxi(most_made, made_now - made)
		most_shown = maxi(most_shown, shown_now - shown)
		made = made_now
		shown = shown_now
	_check(made == 3 and most_made == 1, "one shader is made at a time")
	_check(shown == 2 and most_shown == 1, "and one is drawn at a time")
	_check(view._landing_mark.visible, "the landing site is marked")
	_reached_end = true


## The land can be ready before the globe may be shown.
func _test_opening_a_region_early() -> void:
	GlobeView._seconds_to_prepare = 0.5
	_screen = load("res://scenes/globe/globe_screen.tscn").instantiate()
	_screen.planet_size = 1
	root.add_child(_screen)
	await process_frame
	var view := _screen._view
	_screen.open_region(0)
	while not view.has_land():
		await process_frame
	_check(view._faces.is_empty(), "the land comes before the globe here")
	var deadline := Time.get_ticks_msec() + 10_000
	while _screen.mode != GlobeScreen.Mode.REGION and Time.get_ticks_msec() < deadline:
		await process_frame
	_check(_screen.mode == GlobeScreen.Mode.REGION, "the region opens all the same")
	while view._faces.is_empty():
		await process_frame
	_check(view.has_land(), "its land stays when the globe comes")
	_check(not view._rehearsals.any(func(part: Node3D) -> bool: return part.visible), "and nothing is rehearsed any more")
	_reached_end = true


func _test_far_side_is_hidden() -> void:
	await _open(4)
	var view := _screen._view
	for region: Dictionary in _screen._link.facts.regions:
		_screen._globe_camera.turn_to(_screen._link.region_frame(region.index).basis.y, true)
		await process_frame
		_check(view._faces[region.face].visible, "the face below is drawn")
	_screen._globe_camera.turn_to(Vector3.BACK, true)
	await process_frame
	var eye := _screen._globe_camera.position
	var drawn := view._faces.filter(func(face: Node3D) -> bool: return face.visible).size()
	_check(drawn < 6, "the far side is not drawn")
	_check(eye.length() > _screen._link.facts.radius, "the camera is above the ground")
	_reached_end = true


func _test_reduced_motion() -> void:
	await _open(1)
	Motion.reduced = true
	_screen.open_region(2)
	var seen: Array[float] = []
	while _screen.mode == GlobeScreen.Mode.ZOOMING:
		seen.append(_screen._zoom)
		await process_frame
	_check(seen.all(func(zoom: float) -> bool: return zoom == 0.0), "with reduced motion the view does not fly")
	_check(_screen.mode == GlobeScreen.Mode.REGION, "but arrives")
	_screen.leave_region()
	await _frames(2)
	_check(_screen.mode == GlobeScreen.Mode.GLOBE, "and goes straight back")
	Motion.reduced = false
	_reached_end = true


func _test_failures() -> void:
	await _open(1)
	var stuck := StuckPlanet.new()
	_screen._link.make_planet = func() -> Object: return stuck
	_screen.open_planet("5", 1)
	_check(_text("Status") == tr("globe.status.planet"), "the player sees that the planet is being made")
	stuck.answer = {"type": "globe_failed"}
	await _frames(2)
	_check(_text("Status") == tr("globe.status.no_planet"), "and that it failed")

	_screen.open_region(0)
	await _frames(200)
	_check(_screen._zoom <= GlobeScreen.WAIT_AT, "the camera waits for the land")
	_check(_text("Status") == tr("globe.status.land"), "and says so")
	_check(_button("Leave").visible, "the player can go back meanwhile")
	stuck.answer = {"type": "region_failed"}
	await _until(GlobeScreen.Mode.GLOBE)
	_check(_text("Status") == tr("globe.status.no_land"), "failed land takes the player back and says so")
	_reached_end = true


func _test_no_library() -> void:
	await _open(1)
	_screen._link.make_planet = func() -> Object: return null
	_screen.open_planet("5", 1)
	_check(_text("Status") == tr("globe.status.no_planet"), "a missing library is reported")
	await _tap(MIDDLE)
	_screen.open_region(0)
	_screen.leave_region()
	await _press("Closer")
	_check(_screen.mode == GlobeScreen.Mode.GLOBE, "and nothing breaks")
	_reached_end = true


func _open(size: int) -> void:
	_opened.clear()
	_screen = load(SCREEN).instantiate()
	_screen.planet_size = size
	_screen.region_opened.connect(func(region: Dictionary) -> void: _opened.append(region))
	root.add_child(_screen)
	while _screen._view._faces.is_empty():
		await process_frame
	await _frames(2)


## The camera's place, seen from the planet's centre.
func _eye() -> Transform3D:
	return _screen._view.global_transform.affine_inverse() * root.get_camera_3d().global_transform


func _arrive() -> void:
	await _until(GlobeScreen.Mode.REGION)


func _until(mode: GlobeScreen.Mode) -> void:
	while _screen.mode != mode:
		await process_frame


func _frames(count: int) -> void:
	for i in count:
		await process_frame


func _button(name: String) -> Button:
	return _screen.find_child(name, true, false)


func _text(name: String) -> String:
	return (_screen.find_child(name, true, false) as Label).text


func _press(name: String) -> void:
	await _tap(_button(name).get_global_rect().get_center())


func _tap(at: Vector2) -> void:
	await _touch(at, true)
	await _touch(at, false)


func _touch(at: Vector2, pressed: bool) -> void:
	var event := InputEventScreenTouch.new()
	event.position = at
	event.pressed = pressed
	await _send(event)


func _slide(to: Vector2) -> void:
	var event := InputEventScreenDrag.new()
	event.position = to
	await _send(event)


func _wheel(button: MouseButton) -> void:
	var event := InputEventMouseButton.new()
	event.position = MIDDLE
	event.global_position = MIDDLE
	event.button_index = button
	event.pressed = true
	await _send(event)


func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()
	await process_frame


func _give_up() -> void:
	printerr("The globe tests did not finish.")
	quit(1)


func _check(passed: bool, what: String) -> void:
	if not passed:
		_failed += 1
		printerr("FAILED: %s" % what)
