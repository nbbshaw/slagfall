class_name UpgradeParts
extends Node3D
## What an upgrade adds to the plain shape of a crew or a shield. Each one changes the outline,
## so that it can be told apart from far away and without colour.

## How tall the person is that the parts of a suit are made for, in metres. They are placed from
## the middle of that person, and made smaller for a smaller one.
const PERSON := 6.0

## The upgrade that is drawn. Empty for none.
var fitted := ""


## The upgrade on one crew or shield. Empty for none, and while upgrades are switched off.
static func on(snapshot: Dictionary, kind: String, id: int) -> String:
	for one: Dictionary in snapshot.get("upgrades", {}).get("fitted", []):
		if one.on == kind and one.id == id:
			return one.upgrade
	return ""


## What slag of size 1 costs this shield if it lands on it.
static func shield_damage(snapshot: Dictionary, id: int) -> int:
	return _shield_part(snapshot, id).get("damage_per_size", snapshot.get("damage_per_size", {}).get("shield", 0))


## What this shield loses when it keeps slag of size 1, which lands beside it, from what it covers.
static func shield_blast_damage(snapshot: Dictionary, id: int) -> int:
	return _shield_part(snapshot, id).get("blast_damage_per_size",
			snapshot.get("damage_per_size", {}).get("shield_by_blast", 0))


## The part on this shield, or nothing.
static func _shield_part(snapshot: Dictionary, id: int) -> Dictionary:
	var fitted := on(snapshot, "shield", id)
	for part: Dictionary in snapshot.get("upgrades", {}).get("parts", []):
		if part.upgrade == fitted:
			return part
	return {}


func fit(upgrade: String) -> void:
	if upgrade == fitted:
		return
	fitted = upgrade
	for part in get_children():
		remove_child(part)
		part.queue_free()
	match upgrade:
		"padded_suit":
			_drum(2.4, 2.0, 0.0)
		"runner_frame":
			# Long struts that stand out behind and to the sides.
			for side: float in [-1.0, 1.0]:
				_box(Vector3(0.5, 7.0, 0.5), Vector3(side * 2.6, 0.5, -0.6), side * 0.25)
		"plated_suit":
			_box(Vector3(5.4, 1.8, 3.0), Vector3(0.0, 1.4, 0.0))
			_drum(2.4, 2.0, -0.8)
		"hot_cutter":
			# A long cutter held out in front, and a tank on the back.
			_box(Vector3(0.7, 0.7, 6.0), Vector3(1.4, 0.4, 3.4))
			_box(Vector3(2.0, 0.5, 0.5), Vector3(1.4, 0.4, 6.4))
			_drum(1.1, 3.4, 0.6).position.z = -2.0
		"tuned_dome":
			# Three long legs, low on the ground.
			for leg in 3:
				var turn := TAU * leg / 3.0
				_box(Vector3(4.0, 1.0, 1.2), Vector3(3.0, 0.5, 0.0).rotated(Vector3.UP, turn)).rotation.y = turn
		"wide_dome":
			_drum(0.5, 9.0, 4.5)
			_box(Vector3(7.0, 0.5, 0.5), Vector3(0.0, 8.0, 0.0))
			_box(Vector3(0.5, 0.5, 7.0), Vector3(0.0, 8.0, 0.0))
		"braced_dome":
			_drum(2.4, 1.2, 0.6)
			for corner in 4:
				var at := Vector3(2.6, 2.0, 0.0).rotated(Vector3.UP, TAU * (corner + 0.5) / 4.0)
				_box(Vector3(1.2, 4.0, 1.2), at)


func _drum(radius: float, height: float, middle: float) -> MeshInstance3D:
	var drum := CylinderMesh.new()
	drum.top_radius = radius
	drum.bottom_radius = radius
	drum.height = height
	# Few triangles, because phones draw many of these.
	drum.radial_segments = 12
	drum.rings = 1
	return _add(drum, Vector3.UP * middle)


func _box(size: Vector3, at: Vector3, lean := 0.0) -> MeshInstance3D:
	var box := BoxMesh.new()
	box.size = size
	var part := _add(box, at)
	part.rotation.z = lean
	return part


func _add(mesh: PrimitiveMesh, at: Vector3) -> MeshInstance3D:
	var part := Shapes.shape(mesh, Palette.HULL, true)
	part.position = at
	add_child(part)
	return part
