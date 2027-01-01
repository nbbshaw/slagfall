class_name HiveLook
## The plain shapes of the hive. Each nest or cluster of pods is one mesh, because every mesh
## costs a phone some time.


## Mounds around the highest one, with dark holes towards the player. The First Nest is half as
## large again and has a crown of spikes.
static func nest(first: bool) -> Mesh:
	var mounds := _start()
	var holes := _start()
	var ridges := _start()
	var size := 1.5 if first else 1.0
	_add(mounds, _ball(), Transform3D(Basis.from_scale(Vector3(3.0, 5.6, 3.0) * size), Vector3.ZERO))
	for index in 6:
		var angle := PI / 2.0 + TAU * (index + 0.5) / 6.0
		var out := Vector3(cos(angle), 0.0, sin(angle)) * size
		var tall: float = [2.6, 3.4, 4.0, 3.2, 4.2, 2.9][index] * size
		_add(mounds, _ball(), Transform3D(Basis.from_scale(Vector3(1.9 * size, tall, 1.9 * size)), out * 2.7))
		if out.z > 0.0:
			_add(holes, _ball(), Transform3D(Basis.from_scale(Vector3.ONE * 0.7 * size), out * 4.0 + Vector3.UP * tall * 0.45))
		var spike := 5.0 if first else 1.0
		_add(ridges, _spike(), Transform3D(Basis.from_scale(Vector3(0.45, spike, 0.45)), out * 2.7 + Vector3.UP * (tall + spike * 0.3)))
	_add(holes, _ball(), Transform3D(Basis.from_scale(Vector3.ONE * 0.9 * size), Vector3(0.0, 3.6, 2.0) * size))
	return _finish([[mounds, Palette.ASH], [holes, Palette.ASH_DARK], [ridges, Palette.ASH_LIGHT]])


## A shell with jagged walls, so that nobody takes it for a crater.
static func broken_nest(first: bool) -> Mesh:
	var wide := 5.0 if first else 3.6
	var walls := _start()
	var edges := _start()
	for index in 9:
		var angle := TAU * index / 9.0
		var out := Vector3(cos(angle), 0.0, sin(angle))
		var tall: float = [1.2, 2.3, 1.5, 2.6, 1.8, 2.4, 1.3, 2.1, 1.0][index]
		var turned := Basis(Vector3.UP, -angle) * Basis(Vector3.BACK, 0.25)
		_add(walls, _spike(), Transform3D(turned.scaled_local(Vector3(1.1, tall * 1.3, 2.0)), out * wide + Vector3.UP * tall * 0.4))
		_add(edges, _spike(), Transform3D(turned.scaled_local(Vector3(0.35, tall * 0.5, 0.6)), out * (wide + 0.5) + Vector3.UP * tall * 0.75))
	return _finish([[walls, Palette.ASH], [edges, Palette.ASH_LIGHT]])


static func pods() -> Mesh:
	var eggs := _start()
	for place in pod_places():
		_add(eggs, _ball(), Transform3D(Basis.from_scale(Vector3(1.1, 1.7, 1.1)), place + Vector3.UP * 1.2))
	return _finish([[eggs, Palette.ASH_LIGHT]])


static func pod_places() -> Array[Vector3]:
	var places: Array[Vector3] = []
	for index in 5:
		var angle := PI / 2.0 + TAU * index / 5.0
		places.append(Vector3(cos(angle), 0.0, sin(angle)) * 1.6)
	return places


## A flat body with a wing on each side. Flies towards +Z.
static func watcher() -> Mesh:
	var body := _start()
	var wings := _start()
	_add(body, _ball(), Transform3D(Basis.from_scale(Vector3(0.9, 0.6, 1.8)), Vector3.ZERO))
	for side: float in [-1.0, 1.0]:
		var wing := Basis(Vector3.BACK, side * PI / 2.0).scaled_local(Vector3(0.25, 3.2, 1.0))
		_add(wings, _spike(), Transform3D(wing, Vector3(side * -1.9, 0.2, -0.2)))
	return _finish([[body, Palette.ASH], [wings, Palette.ASH_LIGHT]])


static func _start() -> SurfaceTool:
	var made := SurfaceTool.new()
	made.begin(Mesh.PRIMITIVE_TRIANGLES)
	return made


static func _add(made: SurfaceTool, part: PrimitiveMesh, at: Transform3D) -> void:
	made.append_from(part, 0, at)


static func _finish(parts: Array) -> Mesh:
	var mesh := ArrayMesh.new()
	for part: Array in parts:
		var made: SurfaceTool = part[0]
		var material := StandardMaterial3D.new()
		material.albedo_color = part[1]
		made.set_material(material)
		made.commit(mesh)
	return mesh


## One metre from its middle to its edge.
static func _ball() -> SphereMesh:
	var ball := SphereMesh.new()
	ball.radial_segments = 8
	ball.rings = 4
	ball.radius = 1.0
	ball.height = 2.0
	return ball


## One metre high, and as far from its middle to its edge.
static func _spike() -> CylinderMesh:
	var spike := CylinderMesh.new()
	spike.top_radius = 0.0
	spike.bottom_radius = 1.0
	spike.height = 1.0
	spike.radial_segments = 5
	spike.rings = 1
	return spike
