class_name LandMarking
extends MeshInstance3D
## A ring or disc that lies on generated land and bends with it. It can be moved and scaled like
## any other shape.

const SHADER := preload("res://scenes/region/land/marking.gdshader")
## Keeps rings clear of the ground, of landing zones and of craters.
const RING_LIFT := 0.4
const DISC_LIFT := 0.1

var _radius: float
var _lift: float
## Where the mesh was last made for, and how large.
var _made_at := Vector3.INF
var _made_scale := 0.0


## A ring on the ground, or a flat one while there is no generated land.
static func ring(inner: float, outer: float, colour: Color) -> MeshInstance3D:
	if Ground.land == null:
		return Shapes.shape(Shapes.ring_mesh(inner, outer), colour)
	return LandMarking.new(inner, outer, colour, RING_LIFT)


## A ring with a cross in it, like a sight: where something that was aimed will land. Landing zones
## of slag and the badges of crews are drawn over it.
static func target(radius: float, width: float, colour: Color) -> MeshInstance3D:
	var made := ring(radius - width, radius, colour)
	if made is LandMarking:
		var material := made.material_override as ShaderMaterial
		material.set_shader_parameter("cross_width", width / radius)
		material.render_priority = 0
		return made
	for size: Vector3 in [Vector3(radius * 2.0, 0.1, width), Vector3(width, 0.1, radius * 2.0)]:
		var line := BoxMesh.new()
		line.size = size - Vector3(width, 0.0, width) * 0.5
		made.add_child(Shapes.shape(line, colour))
	return made


func _init(inner: float, outer: float, colour: Color, lift: float) -> void:
	_radius = outer
	_lift = lift
	var material := ShaderMaterial.new()
	material.shader = SHADER
	material.set_shader_parameter("colour", colour)
	material.set_shader_parameter("inner", inner / outer)
	# Craters lie under landing zones, and rings over them and over the domes of shields.
	material.render_priority = -1 if inner == 0.0 else 1
	material_override = material
	set_notify_transform(true)


func _notification(what: int) -> void:
	if what in [NOTIFICATION_ENTER_TREE, NOTIFICATION_TRANSFORM_CHANGED, NOTIFICATION_VISIBILITY_CHANGED]:
		_follow_land()


func _follow_land() -> void:
	if Ground.land == null or not is_visible_in_tree():
		return
	var at := global_position
	var size := global_basis.get_scale().x
	if at == _made_at and size == _made_scale or size <= 0.0:
		return
	_made_at = at
	_made_scale = size
	mesh = Ground.land.patch(at, _radius * size, _lift)
	(material_override as ShaderMaterial).set_shader_parameter(
			"centre", Vector3(at.x, Ground.land.height_at(at.x, at.z), at.z))
