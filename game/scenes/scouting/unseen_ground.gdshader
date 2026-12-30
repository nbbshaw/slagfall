shader_type spatial;
render_mode unshaded, shadows_disabled, depth_draw_never;
// Ground that nobody has seen: dark with still, slanted lines, and a light line where it ends.

uniform vec3 ground_colour : source_color;
uniform vec3 line_colour : source_color;
uniform vec3 edge_colour : source_color;
/// White where the ground has been seen, one pixel for each tile.
uniform sampler2D seen : filter_linear, repeat_disable;
uniform float map_metres = 256.0;

/// Metres from one slanted line to the next, and how much of that is line.
const float SPACING = 5.0;
const float LINE = 0.22;

varying vec2 place;

void vertex() {
	place = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
}

void fragment() {
	// Between the middles of two tiles this goes from 0 to 1, so 0.5 is on the edge of a tile.
	float known = texture(seen, place / map_metres).r;
	float soft = max(fwidth(known), 0.001);
	float across = (place.x + place.y) / SPACING;
	float blur = fwidth(across);
	float from_line = abs(fract(across) - 0.5);
	float line = clamp((LINE * 0.5 - from_line) / max(blur, 0.001) + 0.5, 0.0, 1.0);
	// Far away the lines would shimmer, so they melt into their average.
	line = mix(line, LINE, smoothstep(0.3, 0.7, blur));
	ALBEDO = mix(ground_colour, line_colour, line);
	ALBEDO = mix(ALBEDO, edge_colour, smoothstep(0.3 - soft, 0.3, known));
	ALPHA = clamp((0.5 - known) / soft + 0.5, 0.0, 1.0);
}
