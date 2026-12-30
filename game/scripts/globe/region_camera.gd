class_name RegionCamera
extends MapCamera
## The map camera, for a region reached from the globe. Moving out past its limit leaves the region.

signal left

## How much further out than the limit a player has to ask for.
const PULL_TO_LEAVE := 1.25

var _pull := 1.0


func target() -> Vector3:
	return _target


func distance() -> float:
	return _distance


## Whether the camera moves at the player's wish.
func set_active(active: bool) -> void:
	set_process(active)
	set_process_input(active)
	set_process_unhandled_input(active)
	_pointers.clear()
	_pull = 1.0


func _move_and_zoom(from: Vector2, to: Vector2, factor: float) -> void:
	var wanted := _distance * factor
	super(from, to, factor)
	if factor > 1.0 and wanted > MAX_DISTANCE:
		_pull *= factor
		if _pull >= PULL_TO_LEAVE:
			_pull = 1.0
			left.emit()
	elif factor < 1.0:
		_pull = 1.0
