shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled, depth_test_inverted;

#include "res://scenes/region/zone_strip.gdshaderinc"

// The part of a landing zone that a hill or the pad hides, so that danger always shows. Fainter than the
// part in sight, and without stripes.

uniform vec3 stripe_colour : source_color;
uniform float thickness = 0.2;
uniform bool dashed = false;

uniform float dots = 0.0;

void fragment() {
	float times_longer;
	vec2 place = round_strip(UV, times_longer);
	float radius = place.x;
	float ring = step(1.0 - thickness, radius) * step(radius, 1.0);
	if (dashed) {
		ring *= step(0.5, fract(place.y * round(24.0 * times_longer)));
	}
	if (dots > 0.0) {
		ring = step(0.982, radius) * step(radius, 1.0);
	}
	ALBEDO = stripe_colour;
	ALPHA = max(0.5 * ring, dashed ? 0.0 : 0.12 * step(radius, 1.0));
}
