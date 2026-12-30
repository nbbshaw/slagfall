shader_type spatial;
// Grey ground with a line around each one metre tile and a stronger one every eight.

varying vec2 tile;

void vertex() {
	tile = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;
}

float grid(vec2 at, vec2 blur) {
	vec2 edge = abs(fract(at - 0.5) - 0.5) / max(blur, vec2(0.0001));
	// Fade out where lines would be closer together than pixels.
	return (1.0 - min(min(edge.x, edge.y), 1.0)) * (1.0 - smoothstep(0.2, 0.6, max(blur.x, blur.y)));
}

void fragment() {
	vec2 blur = fwidth(tile);
	float line = max(grid(tile, blur) * 0.35, grid(tile / 8.0, blur / 8.0));
	ALBEDO = mix(vec3(0.3), vec3(0.5), line);
	ROUGHNESS = 1.0;
}
