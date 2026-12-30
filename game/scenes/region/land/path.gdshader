shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled;
// The way to where a crew was sent. UV.x is the distance to its end, in metres.

uniform vec3 colour : source_color;
// How far the crew still has to go.
uniform float left = 0.0;

void fragment() {
	if (UV.x > left) {
		discard;
	}
	ALBEDO = colour;
}
