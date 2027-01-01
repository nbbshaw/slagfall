shader_type spatial;
// Draws every kind of ground on one mesh, in one draw call.
// The mesh must start at the region's corner, with 1 unit to 1 metre.

const int KINDS = 8;

#include "res://art/terrain/land_look.gdshaderinc"

// GroundLight's picture: red for shadow, green for the glow of hot metal and blue for craters.
uniform sampler2D light_map : filter_linear, repeat_disable, hint_default_black;
uniform float light_map_metres = 256.0;
uniform vec3 glow_colour : source_color;
uniform float shadow_shade : hint_range(0.0, 1.0) = 0.42;
// Low enough that metal landing with its glow is no flash of its own.
uniform float glow_strength : hint_range(0.0, 1.0) = 0.2;
uniform vec3 crater_floor : source_color;
uniform vec3 crater_rim : source_color;
// Towards the sun, seen from above.
uniform vec2 sun_way = vec2(-0.94, 0.35);
// How deep the blue of the picture is at the crest of a crater's rim.
const float CREST = 0.45;

varying vec2 metres;

// A dark floor in a rim that the sun lights from one side. Painted on, so that it bends with the
// land and never sinks into it.
vec3 with_crater(vec3 colour, float depth) {
	if (depth < 0.01) {
		return colour;
	}
	vec2 at = metres / light_map_metres;
	vec2 step_aside = vec2(1.5 / float(textureSize(light_map, 0).x), 0.0);
	vec2 inwards = vec2(
			textureLod(light_map, at + step_aside.xy, 0.0).b - textureLod(light_map, at - step_aside.xy, 0.0).b,
			textureLod(light_map, at + step_aside.yx, 0.0).b - textureLod(light_map, at - step_aside.yx, 0.0).b);
	float lit = dot(inwards / max(length(inwards), 0.02), sun_way) * (depth < CREST ? -1.0 : 1.0);
	vec3 rim = mix(colour, crater_rim, 0.6) * (0.75 + 0.45 * lit);
	colour = mix(colour, rim, smoothstep(0.0, 0.2, depth));
	return mix(colour, crater_floor * (0.8 + 0.4 * dot(colour, vec3(0.333))), smoothstep(CREST, 0.85, depth));
}

void vertex() {
	metres = VERTEX.xz;
}

void fragment() {
	vec3 colour = with_shelter(land_look(metres), metres);
	vec3 light = texture(light_map, metres / light_map_metres).rgb;
	colour = with_crater(colour, light.b);
	colour = mix(colour, grid_colour, land_grid(metres));
	ALBEDO = colour * mix(1.0, shadow_shade, light.r) + glow_colour * light.g * glow_strength;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
