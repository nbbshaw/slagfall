class_name MapCamera
extends Camera3D
## Moves over the map by touch, mouse or keyboard, and reports taps on the ground.
##
## Touch: drag to move, pinch to zoom, tap to choose.
## Mouse: drag with any button to move, wheel to zoom, left click to choose, right click
## to let go of what is chosen.
## Keyboard: the map_ actions in the project settings, such as arrows or WASD to move.

signal ground_tapped(point: Vector3)
## A right click asks to drop whatever is chosen.
signal let_go
## A drag that `takes_drag` took, in screen positions. The map stays where it is meanwhile.
signal drag_moved(to: Vector2)
signal drag_ended(to: Vector2, canceled: bool)

const MOUSE := -1
const NOBODY := -2
const PITCH := deg_to_rad(-55.0)
## Measure the flashes of slag that lands before going closer than 24.
const MIN_DISTANCE := 40.0
const MAX_DISTANCE := 360.0
const START_DISTANCE := 180.0
const WHEEL_ZOOM := 0.88
const KEY_ZOOM_PER_SECOND := 2.5
## Screens crossed per second, roughly, at any zoom.
const KEY_PAN_SPEED := 0.8
## How far a finger may slip and still count as a tap, in layout units.
const TAP_SLOP := 12.0

## The area the camera may look at, in metres.
var bounds := Rect2(0, 0, 256, 256):
	set(value):
		bounds = value
		look_at_ground(_target)

## Whether the tap that `ground_tapped` tells of right now came from a finger.
var by_finger := false
## Asked with where a finger or the left mouse button went down, once it begins to drag. If it
## returns true, the drag goes to `drag_moved` and does not move the map.
var takes_drag := Callable()

var _target := Vector3.ZERO
var _distance := START_DISTANCE
## Pointers that are down, by touch index, with their last screen position.
var _pointers: Dictionary[int, Vector2] = {}
var _press_position := Vector2.ZERO
## The mouse button that started the drag. Only its release ends the drag.
var _mouse_button := MOUSE_BUTTON_NONE
var _can_tap := false
## The pointer whose drag was taken, or NOBODY.
var _held := NOBODY


func _ready() -> void:
	look_at_ground(_target)


## Centres the view on a point on the ground, kept inside the bounds.
func look_at_ground(point: Vector3) -> void:
	_target = Vector3(
		clampf(point.x, bounds.position.x, bounds.end.x),
		0.0,
		clampf(point.z, bounds.position.y, bounds.end.y),
	)
	if Ground.land != null:
		_target.y = _height_to_clear_hills()
	var turn := Basis(Vector3.RIGHT, PITCH)
	transform = Transform3D(turn, _target + turn.z * _distance)


## Centres the view on a point and goes back to the usual distance.
func go_to(point: Vector3) -> void:
	_distance = START_DISTANCE
	look_at_ground(point)


## The point on the ground in the middle of the view.
func looking_at() -> Vector3:
	return _target


## How far the camera is from that point, in metres.
func distance() -> float:
	return _distance


## The point on the ground under a screen position.
func ground_at(screen: Vector2) -> Vector3:
	var from := project_ray_origin(screen)
	if Ground.land != null:
		return Ground.land.hit(from, project_ray_normal(screen))
	var hit: Variant = Plane.PLANE_XZ.intersects_ray(from, project_ray_normal(screen))
	return hit if hit != null else _target


## Zooms by a factor, below 1 to move closer, keeping the ground under `screen` still.
func zoom_at(screen: Vector2, factor: float) -> void:
	_move_and_zoom(screen, screen, factor)


func _process(delta: float) -> void:
	if _keys_are_busy():
		return
	var move := Vector2(
		Input.get_action_raw_strength(&"map_right") - Input.get_action_raw_strength(&"map_left"),
		Input.get_action_raw_strength(&"map_down") - Input.get_action_raw_strength(&"map_up"),
	)
	if move != Vector2.ZERO:
		move = move.normalized() * _distance * KEY_PAN_SPEED * delta
		look_at_ground(_target + Vector3(move.x, 0.0, move.y))
	var zoom := Input.get_axis(&"map_zoom_in", &"map_zoom_out")
	if zoom != 0.0:
		zoom_at(get_viewport().get_visible_rect().size / 2.0, pow(KEY_ZOOM_PER_SECOND, zoom * delta))


# Drags and releases are read here, before the interface can take them, so that a
# drag keeps going over a button and still ends there. Only a press that reached the
# map starts one.
func _input(event: InputEvent) -> void:
	if event is InputEventScreenTouch and not event.pressed:
		_release(event.index, event.position, event.canceled)
	elif event is InputEventScreenDrag:
		_drag(event.index, event.position)
	elif _is_emulated(event):
		return
	elif event is InputEventMouseMotion:
		_drag(MOUSE, event.position)
	elif event is InputEventMouseButton and not event.pressed and event.button_index == _mouse_button:
		_release(MOUSE, event.position, event.canceled)


func _unhandled_input(event: InputEvent) -> void:
	# Godot also sends touches as mouse events, so that buttons work.
	if _is_emulated(event):
		return
	if event is InputEventScreenTouch and event.pressed:
		_press(event.index, event.position, true)
	elif event is InputEventMouseButton and event.pressed:
		match event.button_index:
			MOUSE_BUTTON_WHEEL_UP:
				zoom_at(event.position, WHEEL_ZOOM)
			MOUSE_BUTTON_WHEEL_DOWN:
				zoom_at(event.position, 1.0 / WHEEL_ZOOM)
			MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_MIDDLE:
				if MOUSE not in _pointers:
					_mouse_button = event.button_index
					_press(MOUSE, event.position, _mouse_button != MOUSE_BUTTON_MIDDLE)
	elif event is InputEventMagnifyGesture:
		zoom_at(event.position, 1.0 / event.factor)


func _notification(what: int) -> void:
	if what in [NOTIFICATION_APPLICATION_FOCUS_OUT, NOTIFICATION_APPLICATION_PAUSED, NOTIFICATION_DISABLED]:
		_pointers.clear()
		if _held != NOBODY:
			_held = NOBODY
			drag_ended.emit(Vector2.ZERO, true)


## Ends a drag that was taken. The pointer then does nothing until it is pressed again.
func drop_drag() -> void:
	_pointers.erase(_held)
	_held = NOBODY


func _press(index: int, at: Vector2, can_tap: bool) -> void:
	# Leaving the seed box also puts away a phone's keyboard.
	get_viewport().gui_release_focus()
	_can_tap = can_tap and _pointers.is_empty()
	_press_position = at
	_pointers[index] = at


func _release(index: int, at: Vector2, canceled: bool) -> void:
	if index == _held:
		drop_drag()
		drag_ended.emit(at, canceled)
		return
	if _pointers.erase(index) and _can_tap and not canceled:
		_can_tap = false
		if index == MOUSE and _mouse_button == MOUSE_BUTTON_RIGHT:
			let_go.emit()
		else:
			by_finger = index != MOUSE
			ground_tapped.emit(ground_at(at))
			by_finger = false


func _drag(index: int, to: Vector2) -> void:
	if index not in _pointers:
		return
	if index == _held:
		_pointers[index] = to
		drag_moved.emit(to)
		return
	if _held != NOBODY:
		# A second finger does not pull the map away under the first.
		return
	if _can_tap:
		if to.distance_to(_press_position) < TAP_SLOP:
			return
		_can_tap = false
		if (index != MOUSE or _mouse_button == MOUSE_BUTTON_LEFT) and takes_drag.is_valid() \
				and takes_drag.call(_press_position):
			_held = index
			_pointers[index] = to
			drag_moved.emit(to)
			return
	var before := _pointers.values()
	_pointers[index] = to
	var after := _pointers.values()
	if before.size() == 1:
		_move_and_zoom(before[0], after[0], 1.0)
	else:
		# With three or more fingers, the first two decide.
		var old_gap: float = maxf(before[0].distance_to(before[1]), 1.0)
		var new_gap: float = maxf(after[0].distance_to(after[1]), 1.0)
		_move_and_zoom((before[0] + before[1]) / 2.0, (after[0] + after[1]) / 2.0, old_gap / new_gap)


## Zooms, then moves so that the ground that was under `from` is under `to`.
func _move_and_zoom(from: Vector2, to: Vector2, factor: float) -> void:
	var grabbed := ground_at(from)
	_distance = clampf(_distance * factor, MIN_DISTANCE, MAX_DISTANCE)
	look_at_ground(_target)
	if Ground.land == null:
		look_at_ground(_target + grabbed - ground_at(to))
		return
	# The camera may rise over hills on the way, so take a few steps to the right place.
	for step in 6:
		var level := Plane(Vector3.UP, grabbed.y)
		var under: Variant = level.intersects_ray(project_ray_origin(to), project_ray_normal(to))
		if under == null:
			return
		look_at_ground(_target + grabbed - under)


## How far to lift the view, so that the camera stays as high above every hill as it does above
## flat ground when it is closest. 0 unless the camera is close to high land.
func _height_to_clear_hills() -> float:
	var room := (_distance - MIN_DISTANCE) * -sin(PITCH)
	var behind := _target.z + _distance * cos(PITCH)
	var hills := maxf(Ground.land.cover_at(_target.x, _target.z), Ground.land.cover_at(_target.x, behind))
	return maxf(hills - room, 0.0)


## Whether keys go to a control, such as the seed box, a button reached with Tab or the list
## of map targets. A screen reader always keeps something in focus, so then only controls
## that use the arrow keys count.
func _keys_are_busy() -> bool:
	var focused := get_viewport().gui_get_focus_owner()
	return focused != null and (focused.focus_mode == Control.FOCUS_ALL
			or DisplayServer.accessibility_screen_reader_active() != 1)


func _is_emulated(event: InputEvent) -> bool:
	return event is InputEventMouse and event.device == InputEvent.DEVICE_ID_EMULATION
