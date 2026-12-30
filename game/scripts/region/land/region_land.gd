class_name RegionLand
extends RefCounted
## The shape of a run's generated land: its mesh, and how high it is at any place.
##
## The mesh follows the same rules as the land on the globe screen, so that the two match: one
## point in the middle of each tile, and cells cut from their upper right to their lower left
## corner. One more row of points on every side takes the land to the region's edge.
## Heights count from the landing pad, which is at 0.

## How far apart two places on the map may be, in metres, for a tap to miss a crest.
const RAY_STEP := 1.0
## Tiles along each side of a block. The camera only needs to know the highest point of each.
const BLOCK := 4

var ground: PackedByteArray
## How likely slag is to be aimed at each tile. LandMaterial marks the sheltered ones.
var fall_risk: PackedByteArray
var tiles_per_side: int
var size_in_metres: float
var lowest := INF
var highest := -INF
var mesh := ArrayMesh.new()

## In metres, for the middle of each tile.
var _heights := PackedFloat32Array()
## A smooth cover over the land, one height for each block.
var _cover := PackedFloat32Array()
var _blocks: int


## Takes `region()` of the simulation, and the place of the landing pad in its units.
func _init(region: Dictionary, pad: Vector2i) -> void:
	tiles_per_side = region.size
	ground = region.ground
	fall_risk = region.fall_risk
	size_in_metres = tiles_per_side * Ground.TILE_METRES
	var units: PackedInt32Array = region.heights
	@warning_ignore("integer_division")
	var base := units[pad.y / Ground.UNITS_PER_TILE * tiles_per_side + pad.x / Ground.UNITS_PER_TILE]
	_heights.resize(units.size())
	for index in units.size():
		var height := (units[index] - base) / Ground.UNITS_PER_METRE
		_heights[index] = height
		lowest = minf(lowest, height)
		highest = maxf(highest, height)
	_make_mesh()
	_make_cover()


## The height of the mesh at a place, or of its nearest edge outside the map.
func height_at(x: float, z: float) -> float:
	var last := tiles_per_side - 1
	var across := clampf(x / Ground.TILE_METRES - 0.5, 0.0, last)
	var down := clampf(z / Ground.TILE_METRES - 0.5, 0.0, last)
	var column := mini(int(across), last - 1)
	var row := mini(int(down), last - 1)
	across -= column
	down -= row
	var index := row * tiles_per_side + column
	var right := _heights[index + 1]
	var below := _heights[index + tiles_per_side]
	if across + down <= 1.0:
		var corner := _heights[index]
		return corner + across * (right - corner) + down * (below - corner)
	var corner := _heights[index + tiles_per_side + 1]
	return corner + (1.0 - across) * (below - corner) + (1.0 - down) * (right - corner)


## Where a ray from above first meets the land. A ray that misses it gives a place outside the map.
func hit(from: Vector3, direction: Vector3) -> Vector3:
	if direction.y >= 0.0:
		return Vector3(from.x, lowest, from.z) + Vector3(direction.x, 0.0, direction.z) * size_in_metres * 100.0
	var start := maxf((highest - from.y) / direction.y, 0.0)
	var end := maxf((lowest - from.y) / direction.y, start)
	var step := RAY_STEP / maxf(Vector2(direction.x, direction.z).length(), 0.01)
	var before := start
	var at := start
	while at < end:
		at = minf(at + step, end)
		if _is_under(from + direction * at):
			for halving in 12:
				var middle := (before + at) / 2.0
				if _is_under(from + direction * middle):
					at = middle
				else:
					before = middle
			return from + direction * at
		before = at
	return from + direction * end


## A smooth height that is above everything near a place, for keeping the camera out of hills.
func cover_at(x: float, z: float) -> float:
	var block_metres := BLOCK * Ground.TILE_METRES
	var across := clampf(x / block_metres - 0.5, 0.0, _blocks - 1)
	var down := clampf(z / block_metres - 0.5, 0.0, _blocks - 1)
	var column := mini(int(across), _blocks - 2)
	var row := mini(int(down), _blocks - 2)
	var index := row * _blocks + column
	return lerpf(
			lerpf(_cover[index], _cover[index + 1], across - column),
			lerpf(_cover[index + _blocks], _cover[index + _blocks + 1], across - column),
			down - row)


## The highest ground in a circle, for standing something flat on it.
func highest_around(centre: Vector3, radius: float) -> float:
	var top := height_at(centre.x, centre.z)
	for row in range(_line_before(centre.z - radius), _line_before(centre.z + radius) + 2):
		for column in range(_line_before(centre.x - radius), _line_before(centre.x + radius) + 2):
			var point := _point(column, row)
			if Vector2(point.x - centre.x, point.z - centre.z).length() <= radius:
				top = maxf(top, point.y)
	for part in 32:
		var rim := Vector2.from_angle(part * TAU / 32.0) * radius
		top = maxf(top, height_at(centre.x + rim.x, centre.z + rim.y))
	return top


## The part of the land around a place, raised by `lift`. Its points are measured from `centre`
## on the land, and its UV runs from 0 to 1 across the circle, as on a flat plane. The corners
## lie outside the circle, so what draws it must leave them out.
func patch(centre: Vector3, radius: float, lift: float) -> ArrayMesh:
	var first := _line_before(centre.x - radius)
	var last := _line_before(centre.x + radius) + 1
	var top := _line_before(centre.z - radius)
	var bottom := _line_before(centre.z + radius) + 1
	var base := height_at(centre.x, centre.z) - lift
	var points := PackedVector3Array()
	var places := PackedVector2Array()
	for row in range(top, bottom + 1):
		for column in range(first, last + 1):
			var point := _point(column, row) - Vector3(centre.x, base, centre.z)
			points.append(point)
			places.append(Vector2(point.x, point.z) / (2.0 * radius) + Vector2(0.5, 0.5))
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	arrays[Mesh.ARRAY_TEX_UV] = places
	arrays[Mesh.ARRAY_INDEX] = _cells(last - first + 1, bottom - top + 1)
	var out := ArrayMesh.new()
	out.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return out


## The places where a straight way over the map crosses from one triangle to the next, as parts
## of its length from 0 to 1. Between two of them the land does not bend.
func bends(from: Vector2, to: Vector2) -> PackedFloat32Array:
	var out := PackedFloat32Array([0.0, 1.0])
	var a := from / Ground.TILE_METRES - Vector2(0.5, 0.5)
	var b := to / Ground.TILE_METRES - Vector2(0.5, 0.5)
	# Lines down, lines across, and the cuts through the cells.
	for line: Vector2 in [Vector2(a.x, b.x), Vector2(a.y, b.y), Vector2(a.x + a.y, b.x + b.y)]:
		var low := minf(line.x, line.y)
		var high := maxf(line.x, line.y)
		for crossing in range(ceili(low), floori(high) + 1):
			if high > low:
				out.append((crossing - line.x) / (line.y - line.x))
	out.sort()
	return out


func _is_under(point: Vector3) -> bool:
	return (point.x >= 0.0 and point.z >= 0.0 and point.x <= size_in_metres and point.z <= size_in_metres
			and point.y <= height_at(point.x, point.z))


## Points are numbered from -1, on the region's edge, to `tiles_per_side`, on the opposite one.
func _point(column: int, row: int) -> Vector3:
	var last := tiles_per_side - 1
	return Vector3(
			clampf((column + 0.5) * Ground.TILE_METRES, 0.0, size_in_metres),
			_heights[clampi(row, 0, last) * tiles_per_side + clampi(column, 0, last)],
			clampf((row + 0.5) * Ground.TILE_METRES, 0.0, size_in_metres))


## The last line of points that is not past a place, with one more line left after it.
func _line_before(metres: float) -> int:
	return clampi(floori(metres / Ground.TILE_METRES - 0.5), -1, tiles_per_side - 1)


func _make_mesh() -> void:
	var points := PackedVector3Array()
	var normals := PackedVector3Array()
	var last := tiles_per_side - 1
	for row in range(-1, tiles_per_side + 1):
		for column in range(-1, tiles_per_side + 1):
			points.append(_point(column, row))
			var x := clampi(column, 0, last)
			var y := clampi(row, 0, last)
			var left := maxi(x - 1, 0)
			var right := mini(x + 1, last)
			var up := maxi(y - 1, 0)
			var down := mini(y + 1, last)
			var across := (_heights[y * tiles_per_side + right] - _heights[y * tiles_per_side + left]) / (right - left)
			var along := (_heights[down * tiles_per_side + x] - _heights[up * tiles_per_side + x]) / (down - up)
			normals.append(Vector3(-across, Ground.TILE_METRES, -along).normalized())
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = points
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_INDEX] = _cells(tiles_per_side + 2, tiles_per_side + 2)
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)


## Two triangles for each cell of a grid of points.
static func _cells(columns: int, rows: int) -> PackedInt32Array:
	var out := PackedInt32Array()
	for row in rows - 1:
		for column in columns - 1:
			var index := row * columns + column
			var below := index + columns
			out.append_array([index, index + 1, below, index + 1, below + 1, below])
	return out


func _make_cover() -> void:
	@warning_ignore("integer_division")
	_blocks = tiles_per_side / BLOCK
	var peaks := PackedFloat32Array()
	peaks.resize(_blocks * _blocks)
	peaks.fill(-INF)
	for index in _heights.size():
		@warning_ignore("integer_division")
		var block := index / tiles_per_side / BLOCK * _blocks + index % tiles_per_side / BLOCK
		peaks[block] = maxf(peaks[block], _heights[index])
	peaks = _gather(peaks, func(near: Array) -> float: return near.max())
	# Two rounds, so that averaging the peaks with lower ground stays above every hill.
	peaks = _gather(peaks, func(near: Array) -> float: return near.max())
	_cover = _gather(peaks, func(near: Array) -> float:
		return near.reduce(func(sum: float, height: float) -> float: return sum + height) / near.size())


## Works out each block from itself and the blocks around it.
func _gather(blocks: PackedFloat32Array, work: Callable) -> PackedFloat32Array:
	var out := PackedFloat32Array()
	for row in _blocks:
		for column in _blocks:
			var near := []
			for y in range(maxi(row - 1, 0), mini(row + 2, _blocks)):
				for x in range(maxi(column - 1, 0), mini(column + 2, _blocks)):
					near.append(blocks[y * _blocks + x])
			out.append(work.call(near))
	return out
