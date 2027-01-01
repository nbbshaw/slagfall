class_name GunShape
extends BuildingShape
## A gun: a building with a barrel. The barrel hangs down until a crew has set it up, and then
## points at what the gun shoots at. A ring shows how far it shoots, while that is of use.
## With Looks.models, it lies packed until it is set up.

const BARREL := 6.0
## How far the barrel hangs down while the gun is not set up, in radians.
const HANGS := 0.6
const MODEL := "res://art/defences/ground_gun_"
## How high the finished top stands on the finished base, in metres.
const TOP_HEIGHT := 1.25

var _top := Node3D.new()
var _reach_ring: MeshInstance3D


## `far` is how far it shoots, in the simulation's units.
func _init(building: Dictionary, far: int, planned := false) -> void:
	super(building, planned)
	add_child(_top)
	if Looks.models and not planned:
		var top := FinishedModel.new()
		top.show_model(MODEL + "top.glb")
		# The model faces the other way.
		top.rotation.y = PI
		_top.add_child(top)
		_top.position.y = TOP_HEIGHT
	else:
		_add_barrel(planned)
	var metres := far / Ground.UNITS_PER_METRE
	_reach_ring = LandMarking.ring(metres - 0.5, metres, Palette.LAMP)
	_reach_ring.position.y = BASE
	_reach_ring.visible = planned
	add_child(_reach_ring)


func _add_barrel(planned: bool) -> void:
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


func update(building: Dictionary, step: int, steps_per_second: int, upgrade := "") -> void:
	super(building, step, steps_per_second, upgrade)
	_reach_ring.visible = ring.visible
	_top.visible = building.health > 0 and building.ready_at_step <= step
	var is_set_up: bool = building.setup_steps_left == 0
	_top.rotation.x = 0.0 if is_set_up else -HANGS
	if _top.visible and not is_set_up:
		var words := TranslationServer.translate("guns.map.not_set_up")
		label.text = words if label.text.is_empty() else label.text + "\n" + words
		# The model of a packed gun has its own barrel.
		_top.visible = not Looks.models


func solids() -> Dictionary[String, Node3D]:
	var found := super()
	found["top"] = _top
	return found


func _model_for(building: Dictionary, _upgrade: String) -> String:
	if building.health == 0:
		return MODEL + "broken.glb"
	return MODEL + ("base.glb" if building.setup_steps_left == 0 else "packed.glb")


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
