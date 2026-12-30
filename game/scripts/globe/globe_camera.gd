class_name GlobeCamera
extends MapCamera
## Turns the globe with the same touches, mouse and keys as the map. `ground_tapped` gives a point
## on the globe, or zero for the sky. Moving in past its limit asks to enter a region.

signal entered

## How much of the narrower side of the screen the whole globe fills.
const FILL := 0.85
## Stops short of the poles, where left and right lose their meaning.
const MAX_LATITUDE := 1.4
const KEY_TURN_PER_SECOND := 1.2
const TURN_SPEED := 6.0

var radius := 1000.0
## The lowest the camera goes, in metres above the ground.
var lowest := 100.0

var _longitude := 0.0
var _latitude := 0.35
var _wanted_longitude := 0.0
var _wanted_latitude := 0.35
var _altitude := 2000.0


## Shows a whole new globe.
func show_globe(new_radius: float, new_lowest: float) -> void:
	radius = new_radius
	lowest = new_lowest
	_altitude = _whole_altitude()
	place()


## Turns towards a direction from the planet's centre, at once or over the next moments.
func turn_to(direction: Vector3, at_once := false) -> void:
	_wanted_latitude = clampf(asin(clampf(direction.y, -1.0, 1.0)), -MAX_LATITUDE, MAX_LATITUDE)
	_wanted_longitude = atan2(direction.x, direction.z)
	# The short way round.
	_wanted_longitude = _longitude + angle_difference(_longitude, _wanted_longitude)
	if at_once:
		_latitude = _wanted_latitude
		_longitude = _wanted_longitude


## Moves on towards the wanted direction. The screen calls this, also while it zooms.
func turn(delta: float) -> void:
	var part := 1.0 - exp(-TURN_SPEED * delta)
	_longitude = lerpf(_longitude, _wanted_longitude, part)
	_latitude = lerpf(_latitude, _wanted_latitude, part)


func altitude() -> float:
	return _altitude


## The ground straight below: up is `y`, and `z` points south.
func ground_frame() -> Basis:
	var facing := Basis(Vector3.UP, _longitude) * Basis(Vector3.RIGHT, -_latitude)
	return Basis(facing.x, facing.z, -facing.y)


func place() -> void:
	var ground := ground_frame()
	transform = Transform3D(ground * Basis(Vector3.RIGHT, -PI / 2.0), ground.y * (radius + _altitude))


func set_active(active: bool) -> void:
	set_process(active)
	set_process_input(active)
	set_process_unhandled_input(active)
	_pointers.clear()


## The point on the globe under a screen position, or zero for the sky.
func ground_at(screen: Vector2) -> Vector3:
	var from := project_ray_origin(screen)
	var to := from + project_ray_normal(screen) * (_altitude + radius) * 2.0
	var hits := Geometry3D.segment_intersects_sphere(from, to, Vector3.ZERO, radius)
	return hits[0] if hits.size() > 0 else Vector3.ZERO


## The globe has no flat ground to look at.
func look_at_ground(_point: Vector3) -> void:
	pass


func _process(delta: float) -> void:
	if get_viewport().gui_get_focus_owner() is LineEdit:
		return
	var move := Vector2(Input.get_action_raw_strength(&"map_right") - Input.get_action_raw_strength(&"map_left"), Input.get_action_raw_strength(&"map_up") - Input.get_action_raw_strength(&"map_down"))
	if move != Vector2.ZERO:
		move = move.normalized() * KEY_TURN_PER_SECOND * delta
		_turn_by(move.x, move.y)
	var zoom := Input.get_action_raw_strength(&"map_zoom_out") - Input.get_action_raw_strength(&"map_zoom_in")
	if zoom != 0.0:
		_move_and_zoom(Vector2.ZERO, Vector2.ZERO, pow(KEY_ZOOM_PER_SECOND, zoom * delta))


func _move_and_zoom(from: Vector2, to: Vector2, factor: float) -> void:
	var metres := 2.0 * tan(deg_to_rad(fov / 2.0)) * _altitude / get_viewport().get_visible_rect().size.y
	var move := (to - from) * metres / radius
	if move != Vector2.ZERO:
		_turn_by(-move.x, move.y)
	var wanted := _altitude * factor
	_altitude = clampf(wanted, lowest, _whole_altitude() * 1.5)
	place()
	if factor < 1.0 and wanted < lowest:
		entered.emit()


## Turns by angles, to the east and to the north.
func _turn_by(east: float, north: float) -> void:
	_longitude += east / maxf(cos(_latitude), 0.3)
	_latitude = clampf(_latitude + north, -MAX_LATITUDE, MAX_LATITUDE)
	_wanted_longitude = _longitude
	_wanted_latitude = _latitude
	place()


## High enough to see the whole globe on this screen.
func _whole_altitude() -> float:
	var screen := get_viewport().get_visible_rect().size
	var half := tan(deg_to_rad(fov / 2.0)) * minf(screen.x / screen.y, 1.0)
	return maxf(radius / sin(atan(half * FILL)) - radius, lowest * 1.2)
