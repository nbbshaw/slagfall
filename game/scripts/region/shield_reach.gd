class_name ShieldReach
extends Node3D
## The ring around the outpost from inside which a shield covers it. Shown while the player places
## a shield, because one that stands outside leaves the outpost open to slag.

const WIDTH := 0.7


## `radius` is how far the shield reaches, in metres.
func _init(radius: float) -> void:
	var ring := LandMarking.ring(radius - WIDTH, radius, Palette.shown(Palette.HULL_LIGHT))
	ring.position.y = RegionView.FLASH_HEIGHT
	add_child(ring)


## Whether a shield stands over the outpost, also one that is still setting up.
static func covers_pad(snapshot: Dictionary) -> bool:
	var pad := Vector2(snapshot.pad.x, snapshot.pad.y)
	return snapshot.shields.any(func(shield: Dictionary) -> bool:
		return shield.health > 0 and pad.distance_to(Vector2(shield.x, shield.y)) <= shield.radius)
