shader_type spatial;
// Draws every kind of ground on one mesh, in one draw call.
// The mesh must start at the region's corner, with 1 unit to 1 metre.

const int KINDS = 8;

#include "res://art/terrain/land_look.gdshaderinc"

varying vec2 metres;

void vertex() {
	metres = VERTEX.xz;
}

void fragment() {
	vec3 colour = with_shelter(land_look(metres), metres);
	ALBEDO = mix(colour, grid_colour, land_grid(metres));
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
