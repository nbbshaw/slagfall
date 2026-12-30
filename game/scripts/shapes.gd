class_name Shapes
## Makes the plain shapes that stand in for art.


static func shape(mesh: PrimitiveMesh, colour: Color, lit := false) -> MeshInstance3D:
	var material := StandardMaterial3D.new()
	material.albedo_color = colour
	if not lit:
		material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	if colour.a < 1.0:
		material.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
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
