class_name CrewShape
extends Node3D
## One crew, its label, and the way to where it was sent.

## Keeps the path clear of the ground and anything flat on it.
const HEIGHT := 0.15

var from := Vector3.ZERO
var to := Vector3.ZERO
var target := Vector3.ZERO
var body := Node3D.new()
var ring: MeshInstance3D
var path: MeshInstance3D
var goal: MeshInstance3D


func _init(id: int) -> void:
	var capsule := CapsuleMesh.new()
	# Larger than life, to be seen from far away on a phone.
	capsule.radius = 1.8
	capsule.height = 6.0
	var figure := Shapes.shape(capsule, Palette.HULL_LIGHT, true)
	figure.position.y = capsule.height / 2.0
	body.add_child(figure)
	body.add_child(MapLabel.new("Crew %d" % id, 9.0))
	ring = Shapes.shape(Shapes.ring_mesh(3.0, 3.8), Palette.LAMP)
	body.add_child(ring)
	add_child(body)
	path = Shapes.shape(BoxMesh.new(), Palette.HULL_LIGHT)
	add_child(path)
	goal = Shapes.shape(Shapes.ring_mesh(1.6, 2.4), Palette.HULL_LIGHT)
	add_child(goal)


func draw(part_step: float) -> void:
	body.position = from.lerp(to, part_step)
	var way := target - body.position
	var travelling := way.length() > 0.1
	path.visible = travelling
	goal.visible = travelling
	if travelling:
		path.position = body.position + way / 2.0 + Vector3.UP * HEIGHT
		path.rotation.y = atan2(way.x, way.z)
		path.scale = Vector3(0.5, 0.05, way.length())
		goal.position = target + Vector3.UP * HEIGHT
