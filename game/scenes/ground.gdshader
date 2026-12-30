shader_type spatial;
// Plain ground with a line around each tile and a stronger one every eight.

uniform vec3 ground_colour : source_color;
uniform vec3 line_colour : source_color;
uniform float tile_metres = 4.0;

varying vec2 tile;

void vertex() {
	tile = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz / tile_metres;
}

float grid(vec2 at, vec2 blur) {
	vec2 edge = abs(fract(at - 0.5) - 0.5) / max(blur, vec2(0.0001));
	// Fade out where lines would be closer together than pixels.
	return (1.0 - min(min(edge.x, edge.y), 1.0)) * (1.0 - smoothstep(0.2, 0.6, max(blur.x, blur.y)));
}

void fragment() {
	vec2 blur = fwidth(tile);
	float line = max(grid(tile, blur) * 0.35, grid(tile / 8.0, blur / 8.0));
	ALBEDO = mix(ground_colour, line_colour, line);
	ROUGHNESS = 1.0;
}
