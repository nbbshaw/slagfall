class_name GunShape
extends BuildingShape
## A gun: a building with a barrel. The barrel hangs down until a crew has set it up, and then
## points at what the gun shoots at. A ring shows how far it shoots, while that is of use.
## With Looks.models, it lies packed until it is set up.

const BARREL := 6.0
## How far the barrel hangs down while the gun is not set up, in radians.
const HANGS := 0.6
## How wide and long the drum with powder is from its middle, and where it hangs, in metres.
const DRUM := 0.8
const DRUM_LENGTH := 2.4
const DRUM_AT := Vector3(0.0, 0.6, 1.9)
const BARRELS := "res://art/goods/load_powder.glb"
const BARRELS_AT := Vector3(0.0, 0.3, 1.9)
const MODEL := "res://art/defences/ground_gun_"
## How high the finished top stands on the finished base, in metres.
const TOP_HEIGHT := 1.25
## The top and the base that go with each upgrade. What is not here stays as it is.
const TOPS: Dictionary[String, String] = {"heavy_barrel": "top_heavy", "long_barrel": "top_long", "armored_mount": "top_heavy"}
const BASES: Dictionary[String, String] = {"armored_mount": "base_armored"}
## How much thicker and longer the plain barrel is with each top.
const PLAIN: Dictionary[String, Vector2] = {"top": Vector2.ONE, "top_heavy": Vector2(1.7, 0.8), "top_long": Vector2(0.8, 1.5)}

## Whether the run has ended. If the outpost fell during a wave, the last guns still count as loaded.
var is_run_over := false
var _top := Node3D.new()
## Hangs behind the barrel while the gun is loaded with powder.
var _drum := Node3D.new()
var _reach_ring: MeshInstance3D
## How far it shoots, in the simulation's units.
var _far := 0
## One of `PLAIN`.
var _top_look := "top"
## The finished top, or the plain barrel.
var _finished_top: FinishedModel
var _barrel: MeshInstance3D


## `far` is how far it shoots, in the simulation's units.
func _init(building: Dictionary, far: int, planned := false) -> void:
	super(building, planned)
	add_child(_top)
	if Looks.models and not planned:
		_finished_top = FinishedModel.new()
		# The model faces the other way.
		_finished_top.rotation.y = PI
		_top.add_child(_finished_top)
		_top.position.y = TOP_HEIGHT
	else:
		_add_barrel(planned)
	_add_drum()
	_show_top("")
	_show_reach(far)
	_reach_ring.visible = planned


## The ring is made again only when an upgrade changes how far it shoots.
func _show_reach(far: int) -> void:
	if far == _far:
		return
	_far = far
	if _reach_ring != null:
		_reach_ring.queue_free()
	var metres := far / Ground.UNITS_PER_METRE
	_reach_ring = LandMarking.ring(metres - 0.5, metres, Palette.LAMP)
	_reach_ring.position.y = BASE
	add_child(_reach_ring)


func _show_top(upgrade: String) -> void:
	_top_look = TOPS.get(upgrade, "top")
	if _finished_top != null:
		_finished_top.show_model(MODEL + _top_look + ".glb")
		return
	var size := PLAIN[_top_look]
	# It lies on its side, so its length is its height.
	_barrel.scale = Vector3(size.x, size.y, size.x)
	_barrel.position.z = -BARREL * size.y / 2.0


func _add_barrel(planned: bool) -> void:
	var barrel := CylinderMesh.new()
	barrel.top_radius = 0.45
	barrel.bottom_radius = 0.7
	barrel.height = BARREL
	barrel.radial_segments = 8
	_barrel = Shapes.shape(barrel, Color(Palette.HULL_LIGHT, 0.55) if planned else Palette.HULL_DARK, not planned)
	# Lies along the way the top faces.
	_barrel.rotation.x = -PI / 2.0
	_top.add_child(_barrel)
	_top.position.y = BASE + HEIGHT


## The barrels are the ones that powder is carried in.
func _add_drum() -> void:
	_drum.position = BARRELS_AT if Looks.models else DRUM_AT
	_drum.hide()
	_top.add_child(_drum)
	if Looks.models:
		var barrels := FinishedModel.new()
		barrels.show_model(BARRELS)
		_drum.add_child(barrels)
		return
	for part: Array in [[DRUM, DRUM_LENGTH, Palette.HULL_DARK], [DRUM + 0.08, DRUM_LENGTH / 4.0, Palette.HULL_LIGHT]]:
		var round_part := CylinderMesh.new()
		round_part.top_radius = part[0]
		round_part.bottom_radius = part[0]
		round_part.height = part[1]
		round_part.radial_segments = 10
		var drawn := Shapes.shape(round_part, part[2], true)
		# Lies across the barrel.
		drawn.rotation.z = PI / 2.0
		_drum.add_child(drawn)


func update(building: Dictionary, step: int, steps_per_second: int, upgrade := "") -> void:
	super(building, step, steps_per_second, upgrade)
	_show_top(upgrade)
	_show_reach(building.get("reach", _far))
	_reach_ring.visible = ring.visible
	_top.visible = building.health > 0 and building.ready_at_step <= step
	_drum.visible = GunWords.is_loaded(building) and not is_run_over
	var is_set_up: bool = building.setup_steps_left == 0
	_top.rotation.x = 0.0 if is_set_up else -HANGS
	if _top.visible and not is_set_up:
		var words := TranslationServer.translate("guns.map.not_set_up")
		label.text = words if label.text.is_empty() else label.text + "\n" + words
		# The model of a packed gun has its own barrel.
		_top.visible = not Looks.models


func solids() -> Dictionary[String, Node3D]:
	var found := super()
	# A shadow keeps to the name, so more on the top needs another one.
	found[_top_look + " loaded" if _drum.visible else _top_look] = _top
	return found


func _model_for(building: Dictionary, upgrade: String) -> String:
	if building.health == 0:
		return MODEL + "broken.glb"
	return MODEL + (BASES.get(upgrade, "base") if building.setup_steps_left == 0 else "packed") + ".glb"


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
