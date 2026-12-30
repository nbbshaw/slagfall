shader_type spatial;
render_mode unshaded;
#include "res://art/own_sun.gdshaderinc"
// Draws every kind of ground on one mesh, in one draw call.
// The mesh must start at the region's corner, with 1 unit to 1 metre.

const int KINDS = 8;

#include "res://art/terrain/land_look.gdshaderinc"

// GroundLight's picture: red for shadow and green for the glow of hot metal.
uniform sampler2D light_map : filter_linear, repeat_disable, hint_default_black;
uniform float light_map_metres = 256.0;
uniform vec3 glow_colour : source_color;
uniform float shadow_shade : hint_range(0.0, 1.0) = 0.42;
// Low enough that metal landing with its glow is no flash of its own.
uniform float glow_strength : hint_range(0.0, 1.0) = 0.2;

varying vec2 metres;

void vertex() {
	metres = VERTEX.xz;
}

void fragment() {
	vec3 colour = with_shelter(land_look(metres), metres);
	colour = mix(colour, grid_colour, land_grid(metres));
	vec2 light = texture(light_map, metres / light_map_metres).rg;
	ALBEDO = colour * mix(1.0, shadow_shade, light.r) + glow_colour * light.g * glow_strength;
	vec3 sun = (VIEW_MATRIX * vec4(SUN_WAY, 0.0)).xyz;
	ALBEDO = sunlit(ALBEDO, normalize(NORMAL), VIEW, sun, 1.0, 0.0, 0.0, 1.0);
}
