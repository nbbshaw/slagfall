shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled, depth_test_inverted;

#include "res://scenes/region/rough_area.gdshaderinc"

// The part of a rough area that a hill or the outpost hides, as zone_behind.gdshader does it
// for a single zone.

uniform vec3 stripe_colour : source_color;

void fragment() {
	float strength;
	float far = outside((UV * 2.0 - 1.0) * drawn_to, strength);
	ALBEDO = stripe_colour;
	ALPHA = strength * max(0.5 * step(-line_width, far), 0.12);
}
