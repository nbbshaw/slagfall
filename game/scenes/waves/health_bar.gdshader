shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled, depth_test_disabled;
// How much health an enemy has left, as a bar that faces the camera. INSTANCE_CUSTOM.x is the
// share that is left. The bar never gets smaller on the screen than `least` allows.

uniform vec3 colour : source_color;
uniform vec3 empty_colour : source_color;
// Half its width and height in metres.
uniform vec2 size = vec2(2.0, 0.38);
// The same width for each metre from the camera.
uniform float least = 0.012;

varying flat float left;

void vertex() {
	left = INSTANCE_CUSTOM.x;
	vec4 middle = MODELVIEW_MATRIX * vec4(0.0, 0.0, 0.0, 1.0);
	float grow = max(1.0, -middle.z * least / size.x);
	middle.xy += VERTEX.xy * size * grow;
	POSITION = PROJECTION_MATRIX * middle;
}

void fragment() {
	vec2 from_edge = min(UV, 1.0 - UV) * size;
	bool edge = min(from_edge.x, from_edge.y) < 0.08;
	ALBEDO = !edge && UV.x < left ? colour : empty_colour;
}
