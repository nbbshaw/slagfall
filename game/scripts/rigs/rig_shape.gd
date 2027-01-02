class_name RigShape
extends Node3D
## One guard rig: its legs, its top that turns to what it shoots at, its badge, and the way to
## where it was sent. What is left of a lost one is drawn by `wreck`.

const MODEL := "res://art/vehicles/fighter_"
const WRECK := MODEL + "broken.glb"
## The legs and the top that go with each upgrade. What is not here stays as it is.
const BASES: Dictionary[String, String] = {"extra_plates": "base_plated", "double_armor": "base_armored"}
const TOPS: Dictionary[String, String] = {"long_gun": "top_long"}
## The wide armor would hide the ring of a warning, so it is this much larger then.
const ARMORED_RING := 1.4
## How high the finished top stands on the finished legs, in metres.
const TOP_HEIGHT := 1.3
## How fast the top and the whole rig turn, in radians a second.
const TURNS := 5.0
## How high above the ground the badge is, in metres, and how much higher it is on the screen,
## in its own pixels.
const BADGE_HEIGHT := 4.0
const ABOVE := Vector2(0.0, 26.0)
## Keeps what lies on the ground clear of it.
const LIFT := 0.35
## No rig drives this far in one step, in metres.
const JUMP := 6.0
## From this share of its health on, it looks damaged.
const LOOKS_HURT := 0.5

var badge: RigBadge
## Whether it is where it was sent.
var standing := false
## How far it shoots, in the simulation's units. An upgrade changes it.
var reach := 0:
	set(value):
		if reach != value:
			reach = value
			_draw_reach()

var _from := Vector3.ZERO
var _to := Vector3.ZERO
var _corners: Array[Vector3] = []
## Where the enemy is that it shoots at, or null.
var _aim: Variant = null
var _model := ""
var _upgrade := ""
var _heading := 0.0
var _top_heading := 0.0
var _body := Node3D.new()
var _base := Node3D.new()
var _top := Node3D.new()
var _reach: MeshInstance3D
var _path := Shapes.shape(BoxMesh.new(), Palette.HULL_LIGHT)
var _goal := LandMarking.ring(1.6, 2.4, Palette.HULL_LIGHT)
## Lies around it while slag may hurt it where it stands.
var _warning := LandMarking.ring(2.2, 2.8, Palette.shown(Palette.DANGER))
## Takes the place of the path on generated land. Null while the map is flat.
var _land_path: LandPath = LandPath.new(Palette.HULL_LIGHT) if Ground.land != null else null


func _init(rig: Dictionary) -> void:
	_to = Ground.to_world(rig.x, rig.y)
	_from = _to
	if Looks.models:
		_base.add_child(FinishedModel.new())
		_top.add_child(FinishedModel.new())
	else:
		_add_plain_parts()
	_top.position.y = TOP_HEIGHT
	_base.add_child(_top)
	_body.add_child(_base)
	badge = RigBadge.new(rig.id, BADGE_HEIGHT)
	_body.add_child(badge)
	_warning.hide()
	_body.add_child(_warning)
	add_child(_body)
	add_child(_path)
	add_child(_goal)
	if _land_path != null:
		add_child(_land_path)


## Call this before `update`.
func show_upgrade(upgrade: String) -> void:
	_upgrade = upgrade
	_warning.scale = Vector3.ONE * (ARMORED_RING if upgrade == "double_armor" else 1.0)
	if not Looks.models:
		# Plain boxes change their outline too.
		(_base.get_child(0) as Node3D).scale = Vector3(1.5, 1.2, 1.5) if upgrade == "double_armor" else Vector3(1.25, 1.0, 1.25) if upgrade == "extra_plates" else Vector3.ONE
		(_top.get_child(1) as Node3D).scale.z = 1.8 if upgrade == "long_gun" else 1.0


## Takes in a new snapshot. `moved` is false when it is for the same step as the last. `aim` is
## where its enemy is, or null, and `place` its place in the row above the shelter.
func update(rig: Dictionary, max_health: int, moved: bool, aim: Variant, place: int) -> void:
	var here := Ground.to_world(rig.x, rig.y)
	if here.distance_to(_to) > JUMP or (here != _to and not moved):
		_from = here
	elif moved:
		_from = _to
	_to = here
	_aim = aim
	_corners.assign(rig.get("route", []).map(
			func(corner: Dictionary) -> Vector3: return Ground.to_world(corner.x, corner.y)))
	standing = _corners.is_empty() and _from == _to
	_base.visible = not rig.sheltered
	badge.home = _in_row(place) if rig.sheltered else ABOVE
	if not standing:
		badge.offset = badge.home
		# Only those that stand still are among the labels that the map places.
		badge.follow()
	badge.show_health(float(rig.health) / max_health)
	_model = "_damaged" if rig.health <= max_health * LOOKS_HURT else ""
	if Looks.models:
		(_base.get_child(0) as FinishedModel).show_model(MODEL + BASES.get(_upgrade, "base") + _model + ".glb")
		(_top.get_child(0) as FinishedModel).show_model(MODEL + TOPS.get(_upgrade, "top") + _model + ".glb")


## Rigs in the shelter are all in one place. Their badges stand in rows above those of the crews.
static func _in_row(place: int) -> Vector2:
	return Vector2(place % CrewShape.ABREAST - 1, place / CrewShape.ABREAST + 1) * (CrewBadge.SIZE + Vector2(4.0, 4.0)) + Vector2(0.0, 48.0)


func _draw_reach() -> void:
	var was_shown := _reach != null and _reach.visible
	if _reach != null:
		_reach.queue_free()
	var metres := reach / Ground.UNITS_PER_METRE
	_reach = LandMarking.ring(metres - 0.3, metres, Palette.LAMP)
	_reach.visible = was_shown
	_body.add_child(_reach)


func warn(on: bool) -> void:
	_warning.visible = on
	badge.in_zone = on


func choose(on: bool) -> void:
	_reach.visible = on and _base.visible
	badge.choose(on)


## `delta` is how long the last frame took. In a pause nothing turns.
func draw(part_step: float, delta: float) -> void:
	_body.position = _from.lerp(_to, part_step)
	var travels := not _corners.is_empty()
	_goal.visible = travels
	_path.visible = travels and _land_path == null
	if _land_path != null:
		_land_path.visible = travels
	if travels:
		var end := _corners[-1]
		_goal.position = end + Vector3.UP * LIFT
		if _land_path != null:
			_land_path.lay(_body.position, _corners)
		else:
			var way := end - _body.position
			_path.position = _body.position + way / 2.0 + Vector3.UP * LIFT
			_path.rotation.y = atan2(way.x, way.z)
			_path.scale = Vector3(0.5, 0.05, way.length())
		_heading = _turn(_heading, _corners[0] - _body.position, delta)
	_base.rotation.y = _heading
	var ahead := Vector3(sin(_heading), 0.0, cos(_heading))
	_top_heading = _turn(_top_heading, _aim - _body.position if _aim != null else ahead, delta)
	_top.rotation.y = _top_heading - _heading


## Where its shots come from.
func muzzle() -> Vector3:
	return _body.global_position


## What throws its shadow, by a name that also says which model is drawn.
func solids(id: int) -> Dictionary[String, Node3D]:
	return {} if not _base.visible else {"rig %d%s%s" % [id, _upgrade, _model]: _base}


static func wreck(at: Vector3, id: int) -> Node3D:
	var drawn: Node3D
	if Looks.models:
		var model := FinishedModel.new()
		model.show_model(WRECK)
		drawn = model
	else:
		drawn = _box(Vector3(2.4, 0.8, 2.4), Palette.HULL_DARK)
	drawn.position = at
	drawn.rotation.y = id * 2.4
	return drawn


static func _turn(from: float, way: Vector3, delta: float) -> float:
	if Vector2(way.x, way.z).length() < 0.1:
		return from
	var to := atan2(way.x, way.z)
	return to if Motion.reduced else rotate_toward(from, to, TURNS * delta)


func _add_plain_parts() -> void:
	var legs := _box(Vector3(2.2, 1.2, 2.2), Palette.HULL)
	legs.position.y = 0.6
	_base.add_child(legs)
	var head := _box(Vector3(1.2, 0.8, 1.4), Palette.PAINT)
	head.position.y = 0.4
	_top.add_child(head)
	var barrel := _box(Vector3(0.3, 0.3, 1.8), Palette.HULL_DARK)
	barrel.position = Vector3(0.0, 0.5, 1.4)
	_top.add_child(barrel)


static func _box(size: Vector3, colour: Color) -> MeshInstance3D:
	var box := BoxMesh.new()
	box.size = size
	return Shapes.shape(box, colour, true)
