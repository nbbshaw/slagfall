extends RefCounted
## What every file of interface tests starts from. Each file gets a fresh game, and the
## functions in it whose names start with test_ run from top to bottom.

const FakeSim := preload("fake_sim.gd")
const LOG_FOLDER := "user://test_play_logs"
const SETTINGS_FILE := "user://test_settings.cfg"
const SAVE_PATH := "user://test_run.save"

var failed := 0
## Most tests start on the region screen, though the game starts on the menu.
var starts_on_menu := false
var tree: SceneTree

var _main: Main
var screen: RegionScreen
var hud: Hud
var orders: Orders
var view: RegionView
var play_log: PlayLog
var _sim: SimLink
var _camera: MapCamera


## Opens the game on the region screen, in a window of the usual size.
func open_game() -> void:
	Main.with_menu = starts_on_menu
	remove_logs()
	_remove_settings()
	# The player here is not new. test_hints.gd is about those who are.
	for lesson in Lessons.ALL:
		Lessons.learn(lesson)
	remove_save()
	# Without Tally's lasting upgrades, and away from the real file. test_lasting.gd is about those.
	TallyProgress.make = func() -> Object: return null
	TallyProgress.close()
	tree.root.size = Vector2i(1280, 720)
	_main = load("res://scenes/main.tscn").instantiate()
	# Most tests wait on a paused run, and need every frame.
	_main.frame_saver.set_process(false)
	tree.root.add_child(_main)
	if _main.screen is RegionScreen:
		_find_parts()
	elif _main.screen is MainMenu:
		_find_menu()
	await tree.process_frame
	await tree.process_frame



## Finds the parts of the region screen that is open now.
func _find_parts() -> void:
	screen = _main.screen
	hud = screen.get_node("Hud")
	orders = screen.get_node("Orders")
	view = screen.get_node("RegionView")
	play_log = screen.get_node("PlayLog")
	play_log.folder = LOG_FOLDER
	_sim = screen.get_node("SimLink")
	# So that tests never touch, or trip over, a run of the person who starts them.
	_sim.save_path = SAVE_PATH
	hud.notice.hide()
	screen.look_for_save()
	_camera = screen.get_node("MapCamera")


## Keeps the menu away from a real saved run too.
func _find_menu() -> void:
	var menu: MainMenu = _main.screen
	menu.saves.save_path = SAVE_PATH
	menu.saves.make_sim = func() -> Object: return FakeSim.new()
	# The menu opened with the real rules, where maps differ in length.
	menu.pick_map()
	menu.look_for_save()


func close_game() -> void:
	_main.queue_free()
	await tree.process_frame
	TallyProgress.close()
	remove_logs()
	_remove_settings()
	remove_save()


func remove_save() -> void:
	FakeSim.saved.clear()
	for ending: String in ["", ".old", ".new", CraterLog.ENDING]:
		if FileAccess.file_exists(SAVE_PATH + ending):
			DirAccess.remove_absolute(SAVE_PATH + ending)


func remove_logs() -> void:
	if not DirAccess.dir_exists_absolute(LOG_FOLDER):
		return
	for file in DirAccess.get_files_at(LOG_FOLDER):
		DirAccess.remove_absolute(LOG_FOLDER.path_join(file))
	DirAccess.remove_absolute(LOG_FOLDER)


## Goes back to the settings of a new player, away from the real file.
func _remove_settings() -> void:
	DirAccess.remove_absolute(SETTINGS_FILE)
	Settings.path = SETTINGS_FILE


## Finds a control on any panel by its name.
func _control(name: String) -> Control:
	return screen.find_child(name, true, false)


## The bar if this is one of its buttons, which are always in view, or else the row above it, which
## may scroll.
func _row_of(part: Control) -> Control:
	return hud.orders if hud.orders.is_ancestor_of(part) else _control("OrderScroll")


## Scrolls the row above the bar to this, if it is there.
func _scroll_to(part: Control) -> void:
	var scroll := _control("OrderScroll") as ScrollContainer
	if scroll.is_ancestor_of(part):
		scroll.ensure_control_visible(part)


## How much of the panels and lists above the bar does not fit there without scrolling.
func _too_high() -> float:
	return _control("OrderPanels").get_combined_minimum_size().y - _control("OrderScroll").size.y


## Opens what can be built, and chooses from it.
func _tap_in_build(offer: String) -> void:
	for frame in 2:
		await tree.process_frame
	if not _control(offer).is_visible_in_tree():
		await _tap(_centre("Build"))
		for frame in 3:
			await tree.process_frame
	if not _control(offer).is_visible_in_tree():
		await _tap(hud.orders.menu.way_to(_control(offer)).get_global_rect().get_center())
		for frame in 3:
			await tree.process_frame
	await _tap(_centre(offer))


## Opens the orders for the chosen crew if need be, and gives one.
func _tap_crew_order(order: String) -> void:
	await _show_crew_orders()
	await _tap(_centre(order))


func _show_crew_orders() -> void:
	for frame in 2:
		await tree.process_frame
	var button := _control("CrewOrdersOpen") as Button
	if button.is_visible_in_tree() and not button.button_pressed:
		await _tap(_centre("CrewOrdersOpen"))
		for frame in 3:
			await tree.process_frame


func _new_paused_run() -> FakeSim:
	_sim.make_sim = func() -> Object: return FakeSim.new()
	_sim.start(1)
	# Begun, so that an order does not end the pause.
	_sim.set_paused(false)
	_sim.set_paused(true)
	return _sim._sim


## Shows everything the setup panel can hold at once.
func _fill_setup() -> void:
	hud.setup.offer_continue(true)
	hud.setup.show_seed(123456789012345678)


## Where a simulation position is on the screen.
func _on_screen(x: int, y: int) -> Vector2:
	return _camera.unproject_position(Ground.to_world(x, y))


func _check(ok: bool, what: String) -> void:
	if not ok:
		failed += 1
		printerr("FAILED: " + what)


func _text(path: String) -> String:
	var part := _control(path)
	return (part as CrewButton).words if part is CrewButton else part.get("text")


func _pressed(path: String) -> bool:
	return (_control(path) as Button).button_pressed


func _centre(path: String) -> Vector2:
	return _control(path).get_global_rect().get_center()


func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()
	await tree.process_frame


func _touch(index: int, at: Vector2, pressed: bool) -> void:
	var event := InputEventScreenTouch.new()
	event.index = index
	event.position = at
	event.pressed = pressed
	await _send(event)


func _slide(index: int, to: Vector2, relative := Vector2.ZERO) -> void:
	var event := InputEventScreenDrag.new()
	event.index = index
	event.position = to
	event.relative = relative
	await _send(event)


func _tap(at: Vector2) -> void:
	await _touch(0, at, true)
	await _touch(0, at, false)


func _mouse_button(at: Vector2, button: MouseButton, pressed: bool) -> void:
	var event := InputEventMouseButton.new()
	event.position = at
	event.global_position = at
	event.button_index = button
	event.pressed = pressed
	await _send(event)


## As if a mouse had rested long enough for the player to see the preview.
func _look_at_preview() -> void:
	for feature in screen.get_node("Features").get_children():
		if feature is PlacingFeature:
			feature._came_at -= PlacingFeature.GLANCE


func _move_mouse(to: Vector2) -> void:
	var event := InputEventMouseMotion.new()
	event.position = to
	event.global_position = to
	await _send(event)


func _click(at: Vector2) -> void:
	await _mouse_button(at, MOUSE_BUTTON_LEFT, true)
	await _mouse_button(at, MOUSE_BUTTON_LEFT, false)


func _press_key(key: Key) -> void:
	for pressed: bool in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = key
		event.keycode = key
		event.pressed = pressed
		await _send(event)
