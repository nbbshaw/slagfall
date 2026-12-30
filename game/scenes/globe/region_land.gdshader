shader_type spatial;
// The land of one region and around it. Its points move from the curved planet to the flat map as
// `flatten` goes from 0 to 1. At 1 the region looks the same as with LandMaterial.

const int KINDS = 8;
#include "res://art/terrain/land_look.gdshaderinc"

uniform float flatten : hint_range(0.0, 1.0) = 0.0;
uniform float appear : hint_range(0.0, 1.0) = 0.0;
uniform float region_metres = 256.0;
uniform vec3 border_colour : source_color;
// The planet's centre, seen from the region's corner.
uniform vec3 centre;
// How high hills are on the globe, compared with the map.
uniform float relief = 1.0;
// The scenery fades into the sky between these distances from the region's middle.
uniform vec2 fade = vec2(210.0, 380.0);
uniform vec3 sky : source_color;

varying vec2 metres;

void vertex() {
	metres = VERTEX.xz;
	vec3 up = normalize(mix(normalize(CUSTOM0.xyz - centre), vec3(0.0, 1.0, 0.0), flatten));
	// Turn the flat map's normal by as much as the ground is tilted here.
	vec3 normal = normalize(vec3(NORMAL.xz * mix(relief, 1.0, flatten), NORMAL.y).xzy);
	vec3 axis = vec3(up.z, 0.0, -up.x);
	NORMAL = normal * up.y + cross(axis, normal) + axis * dot(axis, normal) / (1.0 + up.y);
	VERTEX = mix(CUSTOM0.xyz, VERTEX, flatten);
}

void fragment() {
	// Appear pixel by pixel, because see-through land would show its far side.
	float grain = fract(52.9829189 * fract(dot(floor(FRAGCOORD.xy), vec2(0.06711056, 0.00583715))));
	if (grain >= appear) {
		discard;
	}
	vec2 from_middle = abs(metres - region_metres * 0.5) - region_metres * 0.5;
	float outside = max(from_middle.x, from_middle.y);
	float border = 1.0 - min(abs(outside) / max(fwidth(outside) * 1.5, 0.01), 1.0);
	float scenery = step(0.0, outside);

	vec3 land = land_look(metres);
	land = mix(land, grid_colour, land_grid(metres) * flatten * (1.0 - scenery));
	land *= 1.0 - 0.6 * scenery * flatten;
	land = mix(land, border_colour, border * 0.8);
	float haze = smoothstep(fade.x, fade.y, length(metres - region_metres * 0.5)) * flatten;
	ALBEDO = land * (1.0 - haze);
	EMISSION = sky * haze;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
