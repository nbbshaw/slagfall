class_name HintMark
extends Node3D
## Points out one thing on the map: a steady ring around it and an arrow above it. The arrow
## moves up and down, or stays still for players who want less movement. Neither flashes.

const RING_INNER := 5.0
const RING_OUTER := 6.0
## Height of the arrow's middle, in metres, clear of the words on the map.
const ARROW_HEIGHT := 13.0
const BOB := 1.2
const BOBS_PER_SECOND := 0.7

var _ring: MeshInstance3D
var _arrow: MeshInstance3D
var _time := 0.0


func _ready() -> void:
	hide()


## Marks something from the snapshot, or nothing for an empty Dictionary.
func point_at(thing: Dictionary) -> void:
	visible = not thing.is_empty()
	if not visible:
		return
	if _arrow == null:
		_make_arrow()
	var at := Ground.to_world(thing.x, thing.y)
	if _ring == null or not at.is_equal_approx(position):
		position = at
		# Made again for each place, because a new run may have other land.
		if _ring != null:
			_ring.queue_free()
		_ring = LandMarking.ring(RING_INNER, RING_OUTER, Palette.LAMP)
		_ring.position.y = RegionView.FLASH_HEIGHT
		add_child(_ring)


func _process(delta: float) -> void:
	if not visible:
		return
	_time += delta
	var bob := 0.0 if Motion.reduced else sin(_time * TAU * BOBS_PER_SECOND) * BOB
	_arrow.position.y = ARROW_HEIGHT + bob


func _make_arrow() -> void:
	var cone := CylinderMesh.new()
	cone.top_radius = 2.2
	cone.bottom_radius = 0.0
	cone.height = 7.0
	cone.radial_segments = 8
	cone.rings = 0
	_arrow = Shapes.shape(cone, Palette.LAMP)
	add_child(_arrow)
