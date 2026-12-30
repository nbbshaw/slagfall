class_name Shapes
## Makes the plain shapes that stand in for art.


static func shape(mesh: PrimitiveMesh, colour: Color, lit := false) -> MeshInstance3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = colour
	if not lit:
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mesh.material = material
	var drawn := MeshInstance3D.new()
	drawn.mesh = mesh
	return drawn


static func ring_mesh(inner: float, outer: float) -> TorusMesh:
	var ring := TorusMesh.new()
	ring.inner_radius = inner
	ring.outer_radius = outer
	ring.rings = 32
	ring.ring_segments = 4
	return ring


## Text that keeps its size on screen at any zoom.
static func label(text: String, height: float) -> Label3D:
	var drawn := Label3D.new()
	drawn.text = text
	drawn.position.y = height
	drawn.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	drawn.no_depth_test = true
	drawn.fixed_size = true
	drawn.pixel_size = 0.0007
	drawn.font_size = 32
	drawn.outline_size = 10
	drawn.modulate = Palette.HULL_LIGHT
	drawn.outline_modulate = Palette.ASH_DARK
	return drawn
