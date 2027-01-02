shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled;

#include "res://scenes/region/zone_strip.gdshaderinc"

// A landing zone: a flat striped ring with a dark edge. A bigger fall has a thicker ring.
// The stripes and edge tell it apart without colour.

uniform vec3 stripe_colour : source_color;
uniform vec3 edge_colour : source_color;
/// Ring thickness as a share of the radius.
uniform float thickness = 0.2;
/// Draws only dashes, for the outer limit of a blast.
uniform bool dashed = false;
/// Stripes that pass a point each second.
uniform float speed = 0.5;

const float STRIPES = 24.0;
const float EDGE = 0.03;

void fragment() {
	float times_longer;
	vec2 place = round_strip(UV, times_longer);
	float radius = place.x;
	// Whole stripes only, so that they meet where the way round ends.
	float stripes = place.y * round(STRIPES * times_longer) + TIME * speed;
	float inner = 1.0 - thickness;
	float ring = step(inner, radius) * step(radius, 1.0);
	float edge = max(step(1.0 - EDGE, radius), step(radius, inner + EDGE));
	float stripe = step(0.5, fract(stripes));
	ALBEDO = mix(mix(stripe_colour, edge_colour, stripe * 0.7), edge_colour, edge);
	// A faint fill, so that the whole danger area reads as one.
	ALPHA = max(ring, 0.18 * step(radius, inner));
	ALBEDO = mix(stripe_colour, ALBEDO, ring);
	if (dashed) {
		// Each dash has a dark edge all round, to show on any ground.
		float across = abs((radius - inner) / thickness - 0.5);
		float along = abs(fract(stripes) - 0.5);
		ALBEDO = across > 0.25 || along > 0.21 ? edge_colour : stripe_colour;
		ALPHA = ring * step(along, 0.25);
	}
}
