class_name UnseenGround
extends MeshInstance3D
## Covers the ground that nobody has seen yet. It is dark and hatched, with a light edge, so it
## does not need colour to be told apart. Seen ground that is not in view now is only dimmer.
## Everything else on the map is drawn over both.

const SHADER := preload("res://scenes/scouting/unseen_ground.gdshader")
## Below craters and landing zones, which start at 0.05 metres.
const LIFT := 0.03

var _material := ShaderMaterial.new()
var _tiles_per_side := 0
var _seen := PackedByteArray()
var _in_view := PackedByteArray()
var _mask: ImageTexture


func _init() -> void:
	_material.shader = SHADER
	_material.render_priority = -2
	_material.set_shader_parameter("ground_colour", Palette.ASH_DARK)
	_material.set_shader_parameter("line_colour", Palette.ASH)
	_material.set_shader_parameter("edge_colour", Palette.HULL)
	material_override = _material


## Fits the map of a new run, given its side in the simulation's units. Comes after the ground.
func cover_map(map_size: int) -> void:
	@warning_ignore("integer_division")
	_tiles_per_side = map_size / Ground.UNITS_PER_TILE
	var metres := map_size / Ground.UNITS_PER_METRE
	position = Vector3.UP * LIFT
	if Ground.land != null:
		mesh = Ground.land.mesh
	else:
		var plane := PlaneMesh.new()
		plane.size = Vector2(metres, metres)
		mesh = plane
		position += Vector3(metres, 0.0, metres) / 2.0
	_material.set_shader_parameter("map_metres", metres)
	_mask = null
	show()


## Both lists have 1 for each tile that has been seen, or that is in view now, in rows from
## the north.
func show_ground(seen: PackedByteArray, in_view: PackedByteArray) -> void:
	_seen = seen
	_in_view = in_view
	var bright := PackedByteArray()
	bright.resize(seen.size() * 2)
	for index in seen.size():
		if seen[index]:
			bright[index * 2] = 255
			if in_view[index]:
				bright[index * 2 + 1] = 255
	var image := Image.create_from_data(_tiles_per_side, _tiles_per_side, false, Image.FORMAT_RG8, bright)
	if _mask == null:
		_mask = ImageTexture.create_from_image(image)
		_material.set_shader_parameter("known_and_in_view", _mask)
	else:
		_mask.update(image)


## Whether someone has seen the ground at this simulation position.
func is_seen(at: Vector2i) -> bool:
	return _has(_seen, at)


## Whether someone sees it now.
func is_in_view(at: Vector2i) -> bool:
	return _has(_in_view, at)


func _has(tiles: PackedByteArray, at: Vector2i) -> bool:
	var tile := at / Ground.UNITS_PER_TILE
	var index := tile.y * _tiles_per_side + tile.x
	return index < 0 or index >= tiles.size() or tiles[index] != 0
