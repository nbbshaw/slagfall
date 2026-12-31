shader_type spatial;
render_mode unshaded, shadows_disabled, depth_draw_never;
// Ground that nobody has seen: dark with still, slanted lines, and a light line where it ends.
// Seen ground that nobody is near is dimmer, without lines.

uniform vec3 ground_colour : source_color;
uniform vec3 line_colour : source_color;
uniform vec3 edge_colour : source_color;
/// One pixel for each tile: red where the ground has been seen, green where it is in view now.
uniform sampler2D known_and_in_view : filter_linear, repeat_disable;
uniform float map_metres = 256.0;

/// Metres from one slanted line to the next, and how much of that is line.
const float SPACING = 5.0;
const float LINE = 0.22;
/// How much of the light is gone where nobody is near.
const float DIM = 0.5;

varying vec2 place;

void vertex() {
	place = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
}

void fragment() {
	// Between the middles of two tiles this goes from 0 to 1, so 0.5 is on the edge of a tile.
	vec2 mask = texture(known_and_in_view, place / map_metres).rg;
	float known = mask.r;
	float soft = max(fwidth(known), 0.001);
	float across = (place.x + place.y) / SPACING;
	float blur = fwidth(across);
	float from_line = abs(fract(across) - 0.5);
	float line = clamp((LINE * 0.5 - from_line) / max(blur, 0.001) + 0.5, 0.0, 1.0);
	// Far away the lines would shimmer, so they melt into their average.
	line = mix(line, LINE, smoothstep(0.3, 0.7, blur));
	ALBEDO = mix(ground_colour, line_colour, line);
	ALBEDO = mix(ALBEDO, edge_colour, smoothstep(0.3 - soft, 0.3, known));
	float hidden = clamp((0.5 - known) / soft + 0.5, 0.0, 1.0);
	ALBEDO = mix(ground_colour, ALBEDO, hidden);
	ALPHA = max(hidden, DIM * (1.0 - smoothstep(0.2, 0.8, mask.g)));
}
