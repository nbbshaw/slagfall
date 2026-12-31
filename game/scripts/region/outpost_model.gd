class_name OutpostModel
extends Node3D
## The finished look of the command outpost, which the code calls the pad: whole, damaged, or in
## ruins. Its crane swings over the landing circle when metal comes in.

## The first look stays above this share of its health, the second until it is lost. Loaded when
## first drawn, so that they take no memory while Looks.models is off.
const WHOLE := "res://art/outpost/command_outpost.glb"
const DAMAGED := "res://art/outpost/command_outpost_damaged.glb"
const BROKEN := "res://art/outpost/command_outpost_broken.glb"
const CRANE := "res://art/outpost/outpost_crane.glb"
const DAMAGED_FROM := 0.5
## How far the outpost reaches from its middle, in metres.
const RADIUS := 10.0
const CRANE_PLACE := Vector3(7.3, 0.75, -0.4)
## How far the crane swings, in radians, and how long that takes there and back, in seconds.
const SWING := deg_to_rad(50.0)
const SWING_SECONDS := 3.0
## The least time from one swing to the next, in seconds.
const REST_SECONDS := 10.0

var _whole := _load_part(WHOLE)
var _damaged := _load_part(DAMAGED)
var _broken := _load_part(BROKEN)
var _crane := _load_part(CRANE)
## Seconds since the last swing began.
var _since_swing := REST_SECONDS


func _init() -> void:
	_crane.position = CRANE_PLACE
	for part: Node3D in [_whole, _damaged, _broken, _crane]:
		add_child(part)
	show_health(1, 1)


func _ready() -> void:
	set_process(false)


func show_health(health: int, most: int) -> void:
	_broken.visible = health <= 0
	_damaged.visible = health > 0 and health <= most * DAMAGED_FROM
	_whole.visible = not (_broken.visible or _damaged.visible)
	_crane.visible = not _broken.visible


## Swings the crane once, unless it has only just done so or the player wants less movement.
func swing_crane() -> void:
	if not Motion.reduced and _since_swing >= REST_SECONDS:
		_since_swing = 0.0
		set_process(true)


## Stands still in a pause, like everything else.
func _process(delta: float) -> void:
	if FrameSaver.saving:
		return
	_since_swing += delta
	var part := minf(_since_swing / SWING_SECONDS, 1.0)
	# There and back, slowly at both ends.
	_crane.rotation.y = SWING * (1.0 - cos(TAU * part)) / 2.0
	set_process(_since_swing < REST_SECONDS)


static func _load_part(path: String) -> Node3D:
	return (load(path) as PackedScene).instantiate()
