class_name GunShape
extends BuildingShape
## A gun: a building with a barrel. The barrel hangs down until a crew has set it up, and then
## points at what the gun shoots at. A ring shows how far it shoots, while that is of use.

const BARREL := 6.0
## How far the barrel hangs down while the gun is not set up, in radians.
const HANGS := 0.6

var _top := Node3D.new()
var _reach_ring: MeshInstance3D


## `far` is how far it shoots, in the simulation's units.
func _init(building: Dictionary, far: int, planned := false) -> void:
	super(building, planned)
	var barrel := CylinderMesh.new()
	barrel.top_radius = 0.45
	barrel.bottom_radius = 0.7
	barrel.height = BARREL
	barrel.radial_segments = 8
	var drawn := Shapes.shape(barrel, Color(Palette.HULL_LIGHT, 0.55) if planned else Palette.HULL_DARK, not planned)
	# Lies along the way the top faces.
	drawn.rotation.x = -PI / 2.0
	drawn.position.z = -BARREL / 2.0
	_top.add_child(drawn)
	_top.position.y = BASE + HEIGHT
	add_child(_top)
	var metres := far / Ground.UNITS_PER_METRE
	_reach_ring = LandMarking.ring(metres - 0.5, metres, Palette.LAMP)
	_reach_ring.position.y = BASE
	_reach_ring.visible = planned
	add_child(_reach_ring)


func update(building: Dictionary, step: int, steps_per_second: int) -> void:
	super(building, step, steps_per_second)
	_reach_ring.visible = ring.visible
	_top.visible = building.health > 0 and building.ready_at_step <= step
	var is_set_up: bool = building.setup_steps_left == 0
	_top.rotation.x = 0.0 if is_set_up else -HANGS
	if _top.visible and not is_set_up:
		var words := TranslationServer.translate("guns.map.not_set_up")
		label.text = words if label.text.is_empty() else label.text + "\n" + words


func show_ring(on: bool) -> void:
	super(on)
	_reach_ring.visible = on


func show_allowed(allowed: bool) -> void:
	super(allowed)
	_top.visible = allowed


## Turns to a place on the map, in the simulation's units.
func aim_at(x: int, y: int) -> void:
	var way := Ground.to_world(x, y) - position
	if Vector2(way.x, way.z).length() > 0.1:
		_top.rotation.y = atan2(-way.x, -way.z)
