class_name EnemyKinds
## What each kind of enemy looks like, and how much room it takes. One that is not here looks
## like a marcher.

## `model` and `wreck` are used when finished models are on. `top` stands this high on the rest
## and turns by itself. `bar` is how high the health bar is, `ring` how many times as large the
## ring under it is as a marcher's, and `room` how far others keep from its middle at the pad.
## `width`, from the middle, and `height` are where it can be touched. All in metres.
const ALL: Dictionary[String, Dictionary] = {
	"marcher": {"model": "marcher", "wreck": "marcher_dark", "bar": 4.4, "ring": 1.0, "room": 2.1, "width": 1.8, "height": 3.0},
	"climber": {"model": "climber", "wreck": "climber_dark", "bar": 3.9, "ring": 1.0, "room": 2.1, "width": 1.8, "height": 2.4},
	"roofback": {"model": "roofback", "wreck": "roofback_dark", "bar": 5.2, "ring": 1.7, "room": 3.7, "width": 3.6, "height": 3.6},
	"lobber": {"model": "lobber_base", "top": "lobber_top", "wreck": "lobber_dark", "bar": 6.7, "ring": 1.6, "room": 3.7, "width": 3.4, "height": 5.6},
}
const TOP_HEIGHT := 1.8
const MODELS := "res://art/machines/%s.glb"
## Lies on its side when it is wrecked.
const ON_ITS_SIDE := Transform3D(Basis(Vector3.RIGHT, Vector3.BACK, Vector3.DOWN), Vector3.UP * 0.8)


static func of(kind: String) -> Dictionary:
	return ALL[kind if kind in ALL else "marcher"]


static func body(kind: String) -> Mesh:
	return _model(of(kind).model) if Looks.models else _plain(kind, Palette.shown(Palette.MACHINE), Transform3D.IDENTITY).commit()


## The part that turns by itself, or null for a kind that has none.
static func top(kind: String) -> Mesh:
	if not of(kind).has("top"):
		return null
	if Looks.models:
		return _model(of(kind).top)
	var tube := CylinderMesh.new()
	tube.top_radius = 0.7
	tube.bottom_radius = 0.7
	tube.height = 3.4
	tube.radial_segments = 6
	var made := SurfaceTool.new()
	_add(made, tube, Transform3D(Basis(Vector3.RIGHT, PI / 5.0), Vector3.UP * 1.4), Palette.shown(Palette.MACHINE))
	return made.commit()


## Dark, and without finished models with a small rusty part, so that it does not look like cold slag.
static func wreck(kind: String) -> Mesh:
	if Looks.models:
		return _model(of(kind).wreck)
	var plate := BoxMesh.new()
	plate.size = Vector3(1.2, 0.5, 0.3)
	var rusty := SurfaceTool.new()
	_add(rusty, plate, Transform3D(Basis.IDENTITY, Vector3(0.0, 0.8, -1.55)), Palette.OLD_RUST)
	return rusty.commit(_plain(kind, Palette.ASH_DARK, ON_ITS_SIDE).commit())


static func _model(model: String) -> Mesh:
	var scene: Node = (load(MODELS % model) as PackedScene).instantiate()
	var mesh: Mesh = scene.find_children("*", "MeshInstance3D", true, false)[0].mesh
	scene.free()
	if Palette.colour_blind_friendly:
		return Repainted.copy(mesh, {Palette.MACHINE: Palette.shown(Palette.MACHINE)})
	return mesh


## Sharp, unlike everything that is ours. `lies` turns the whole of it.
static func _plain(kind: String, colour: Color, lies: Transform3D) -> SurfaceTool:
	var spike := CylinderMesh.new()
	spike.top_radius = 0.0
	spike.bottom_radius = 1.5
	spike.height = 3.0
	spike.radial_segments = 4
	spike.rings = 0
	var made := SurfaceTool.new()
	var size := Vector3(0.8, 0.6, 0.8) if kind == "climber" else Vector3(2.0, 0.6, 2.0) if kind == "lobber" else Vector3.ONE
	# On its side, a spike lies around its own middle.
	var foot := 0.0 if lies != Transform3D.IDENTITY else 1.5 * size.y
	_add(made, spike, lies * Transform3D(Basis.from_scale(size), Vector3.UP * foot), colour)
	if kind == "roofback":
		var roof := BoxMesh.new()
		roof.size = Vector3(7.0, 0.5, 7.0)
		_add(made, roof, lies * Transform3D(Basis.IDENTITY, Vector3.UP * (foot + 1.8)), colour)
	return made


static func _add(made: SurfaceTool, mesh: Mesh, at: Transform3D, colour: Color) -> void:
	made.append_from(mesh, 0, at)
	var material := StandardMaterial3D.new()
	material.albedo_color = colour
	made.set_material(material)
