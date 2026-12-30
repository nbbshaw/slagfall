class_name ShieldShape
extends Node3D
## A shield: a clear dome while it works, and only its outline while it does not.

const HEIGHT := 0.3
## How wide the post is at its foot, from its middle.
const POST := 1.6

var ring := LandMarking.ring(3.0, 3.8, Palette.LAMP)

## In metres.
var radius := 0.0

var label := MapLabel.new("", 12.0)

## The post in the middle.
var stand: MeshInstance3D

var _dome: MeshInstance3D
var _edge: MeshInstance3D
var _parts := UpgradeParts.new()


func _init(shield: Dictionary) -> void:
	_cover(shield.radius / Ground.UNITS_PER_METRE)
	var post := CylinderMesh.new()
	post.top_radius = 0.8
	post.bottom_radius = POST
	post.height = 4.0
	stand = Shapes.shape(post, Palette.HULL, true)
	stand.position.y = post.height / 2.0
	add_child(stand)
	add_child(_parts)
	ring.position.y = HEIGHT
	add_child(ring)
	# Each a line higher, so that two shields side by side can both be read.
	label.home.y = 70.0 * ((shield.id - 1) % 3)
	add_child(label)


## Shows an upgrade, or none if it is empty.
func fit(upgrade: String) -> void:
	_parts.fit(upgrade)


## Draws the dome and its edge. An upgrade can change how far they reach.
func _cover(new_radius: float) -> void:
	if _dome != null and new_radius == radius:
		return
	radius = new_radius
	for old: Node in [_dome, _edge]:
		if old != null:
			remove_child(old)
			old.queue_free()
	var half := SphereMesh.new()
	half.radius = radius
	half.height = radius
	half.is_hemisphere = true
	if Ground.land != null:
		# A whole ball, so that no gap shows where the land falls away.
		half.is_hemisphere = false
		half.height = radius * 2.0
	_dome = Shapes.shape(half, Color(Palette.shown(Palette.SHIELD), 0.22))
	add_child(_dome)
	_edge = LandMarking.ring(radius - 0.4, radius, Palette.shown(Palette.SHIELD))
	_edge.position.y = HEIGHT
	add_child(_edge)


func update(shield: Dictionary, step: int, steps_per_second: int) -> void:
	position = Ground.to_world(shield.x, shield.y)
	_cover(shield.radius / Ground.UNITS_PER_METRE)
	var steps_to_ready: int = shield.ready_at_step - step
	_dome.visible = shield.health > 0 and steps_to_ready <= 0
	if shield.health == 0:
		label.text = tr("screen.map.broken")
	elif steps_to_ready > 0:
		label.text = tr("screen.map.ready_in").format(
				{"seconds": ceili(float(steps_to_ready) / steps_per_second)})
	else:
		label.text = "%d/%d" % [shield.health, shield.max_health]
