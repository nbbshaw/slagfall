shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled;

#include "res://scenes/region/rough_area.gdshaderinc"

// Rough areas that overlap, drawn like a single one: dots, with one thin line round them all.

uniform vec3 stripe_colour : source_color;
uniform vec3 edge_colour : source_color;
/// Metres between the dots.
uniform float dots_apart = 3.0;

void fragment() {
	vec2 at = (UV * 2.0 - 1.0) * drawn_to;
	float far = outside(at);
	float from_dot = length(fract(at / dots_apart) - 0.5);
	float line = step(-line_width, far);
	ALBEDO = mix(stripe_colour, edge_colour, step(0.16, from_dot) * step(from_dot, 0.24) * (1.0 - line));
	ALPHA = step(far, 0.0) * max(line, max(0.1, 0.9 * step(from_dot, 0.24)));
}
