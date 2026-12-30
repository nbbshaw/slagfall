shader_type spatial;
// One face of the globe. Land under the open region sinks, so that its detailed map shows.

const int KINDS = 8;
#include "res://art/terrain/land_look.gdshaderinc"

// Regions along each edge of the face.
uniform float regions = 4.0;
uniform float region_metres = 256.0;
uniform vec3 border_colour : source_color;
uniform vec3 chosen_colour : source_color;
// The chosen region on this face, or a place outside it.
uniform vec2 chosen = vec2(-1.0);

// Towards the open region, and how far around it the land sinks, as angles.
uniform vec3 focus = vec3(0.0, 1.0, 0.0);
uniform float sink_inner = 0.0;
uniform float sink_outer = 0.1;
uniform float sink_metres = 0.0;
// How far the land has faded into the sky.
uniform vec3 sky : source_color;
uniform float haze = 0.0;

varying vec2 metres;

void vertex() {
	metres = UV;
	vec3 up = normalize(VERTEX);
	float away = acos(clamp(dot(up, focus), -1.0, 1.0));
	VERTEX -= up * sink_metres * (1.0 - smoothstep(sink_inner, sink_outer, away));
}

void fragment() {
	vec2 place = metres / region_metres;
	vec2 blur = max(fwidth(place), vec2(0.00001));
	vec2 from_border = abs(fract(place - 0.5) - 0.5) / blur;
	float border = 1.0 - min(min(from_border.x, from_border.y) / 1.5, 1.0);
	// A thick outline, which does not depend on colour.
	vec2 inside = min(place - chosen, chosen + 1.0 - place) / blur;
	float edge = min(inside.x, inside.y);
	float outline = clamp(edge + 1.0, 0.0, 1.0) * clamp(6.0 - edge, 0.0, 1.0);

	vec3 land = mix(land_look(metres), border_colour, border * 0.8);
	land = mix(land, chosen_colour, outline);
	ALBEDO = land * (1.0 - haze);
	EMISSION = sky * haze;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
