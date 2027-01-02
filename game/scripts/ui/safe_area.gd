class_name SafeArea
extends MarginContainer
## Keeps a screen's controls clear of cameras, notches and rounded corners. Every screen has
## one, and everything that is read or pressed goes inside it. Only backgrounds and the map
## go outside.

const GAP := 12
## Godot does not say how round a phone's corners are, so this allows for more than usual.
const CORNER := 60.0
## This far from both edges, a square corner is inside a corner that is CORNER round.
const PHONE_GAP := 18
## How often to look for the camera, in seconds. A phone that is turned right over keeps its
## size, so nothing says that the camera is at the other side now.
const LOOK_EVERY := 1.0
## On a computer, a window larger than this makes everything larger, or the buttons would be
## small and far apart from each other in a corner of a large screen.
const COMFORTABLE := Vector2(1600.0, 900.0)
## In steps, so that lines and letters stay sharp.
const SCALE_STEP := 0.25

var on_phone := OS.has_feature("mobile")
## The part of the display without cameras and notches, in pixels. A test replaces it.
var clear_part: Callable = DisplayServer.get_display_safe_area
## How much of the window the on-screen keyboard covers, in pixels. A test replaces it.
var keyboard_height: Callable = DisplayServer.virtual_keyboard_get_height

var _fitted_to := Rect2i()


## This comes before anything inside is ready. So the margins are set first, also when a phone
## is turned, and panels that measure their `room` find the new one.
func _enter_tree() -> void:
	get_window().size_changed.connect(_fit_screen)
	_fit_screen()


func _exit_tree() -> void:
	get_window().size_changed.disconnect(_fit_screen)


func _ready() -> void:
	set_process(DisplayServer.has_feature(DisplayServer.FEATURE_VIRTUAL_KEYBOARD))
	if on_phone:
		var timer := Timer.new()
		timer.timeout.connect(look_for_camera)
		add_child(timer)
		timer.start(LOOK_EVERY)


## Moves everything if the camera has gone to another side.
func look_for_camera() -> void:
	if clear_part.call() != _fitted_to:
		_fit_screen()


## While the on-screen keyboard would cover the box being typed in, everything moves up.
## Godot does not say when the keyboard opens, so this looks every frame.
func _process(_delta: float) -> void:
	var lift := 0.0
	var box := get_viewport().gui_get_focus_owner()
	var covered: float = keyboard_height.call() / get_window().content_scale_factor
	if covered > 0.0 and (box is LineEdit or box is TextEdit) and is_ancestor_of(box):
		var bottom := box.get_global_rect().end.y - position.y
		lift = maxf(bottom + GAP - (get_viewport_rect().size.y - covered), 0.0)
	if not is_equal_approx(position.y, -lift):
		position.y = -lift


## How much of the screen a control has to share with others, inside its safe area.
static func room(control: Control) -> Vector2:
	var size := control.get_viewport_rect().size
	var parent := control.get_parent()
	while parent != null and parent is not SafeArea:
		parent = parent.get_parent()
	if parent != null:
		for side: String in ["margin_left", "margin_right"]:
			size.x -= parent.get_theme_constant(side)
		for side: String in ["margin_top", "margin_bottom"]:
			size.y -= parent.get_theme_constant(side)
	return size


## How large one layout unit is on a computer, in pixels. Windows does not always tell Godot how
## large the player wants things, so the size of the window counts too.
static func scale_on_computer(window: Vector2, system_scale: float) -> float:
	var share := window / COMFORTABLE
	return maxf(maxf(snappedf(minf(share.x, share.y), SCALE_STEP), system_scale), 1.0)


## Makes one layout unit about 1/160 inch on phones, so that a 48 unit button is
## finger sized on every screen.
func _fit_screen() -> void:
	var window := get_window()
	if OS.has_feature("mobile"):
		window.content_scale_factor = maxf(DisplayServer.screen_get_dpi() / 160.0, 1.0)
	else:
		window.content_scale_factor = scale_on_computer(window.size, DisplayServer.screen_get_scale())

	var safe := Rect2(Vector2.ZERO, window.size)
	if on_phone:
		_fitted_to = clear_part.call()
		safe = safe.intersection(Rect2(_fitted_to))
	var margins := {
		"margin_left": safe.position.x,
		"margin_top": safe.position.y,
		"margin_right": window.size.x - safe.end.x,
		"margin_bottom": window.size.y - safe.end.y,
	}
	for side: String in margins:
		add_theme_constant_override(side, (PHONE_GAP if on_phone else GAP) + ceili(margins[side] / window.content_scale_factor))
