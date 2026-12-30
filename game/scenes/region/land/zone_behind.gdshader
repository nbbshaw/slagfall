shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled, depth_test_inverted;
// The part of a landing zone that a hill or the pad hides, so that danger always shows. Fainter than the
// part in sight, and without stripes.

uniform vec3 stripe_colour : source_color;
uniform float thickness = 0.2;
uniform bool dashed = false;

void fragment() {
	vec2 at = UV * 2.0 - 1.0;
	float radius = length(at);
	float ring = step(1.0 - thickness, radius) * step(radius, 1.0);
	if (dashed) {
		ring *= step(0.5, fract(atan(at.y, at.x) / TAU * 24.0));
	}
	ALBEDO = stripe_colour;
	ALPHA = max(0.5 * ring, dashed ? 0.0 : 0.12 * step(radius, 1.0));
}
