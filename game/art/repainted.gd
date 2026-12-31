class_name Repainted
## Finished models in other colours, for the colour-blind friendly ones.


## A copy of a model's mesh with some palette colours changed, given as old and new.
##
## Models read their colours from textures they share with everything else, so the copy gets
## textures of its own. It keeps the shader, which costs the most memory.
static func copy(mesh: Mesh, changes: Dictionary[Color, Color]) -> Mesh:
	var repainted: Mesh = mesh.duplicate()
	var material: ShaderMaterial = mesh.surface_get_material(0).duplicate()
	for colours: StringName in [&"palette", &"glow"]:
		material.set_shader_parameter(colours, _changed(material.get_shader_parameter(colours), changes))
	repainted.surface_set_material(0, material)
	return repainted


static func _changed(texture: Texture2D, changes: Dictionary[Color, Color]) -> Texture2D:
	var image := texture.get_image()
	for y in image.get_height():
		for x in image.get_width():
			var colour := image.get_pixel(x, y)
			for old in changes:
				if colour.is_equal_approx(old):
					image.set_pixel(x, y, changes[old])
	return ImageTexture.create_from_image(image)
