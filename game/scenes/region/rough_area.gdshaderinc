// The shape of a rough area: several circles, or circles drawn out along the wind, as one.

const int MOST_PARTS = 32;
/// The middles of both ends of each part, in metres from the middle of the whole.
uniform vec4 ends[MOST_PARTS];
uniform float radii[MOST_PARTS];
uniform int parts = 0;
/// Half the width of what this is drawn on, in metres.
uniform float drawn_to = 1.0;
/// Of the line round the whole, in metres.
uniform float line_width = 0.5;

/// How far a place is outside the whole shape, in metres. Less than 0 inside.
float outside(vec2 at) {
	float nearest = 1e6;
	for (int part = 0; part < parts; part++) {
		vec2 off = at - ends[part].xy;
		vec2 way = ends[part].zw - ends[part].xy;
		float along = clamp(dot(off, way) / max(dot(way, way), 0.001), 0.0, 1.0);
		nearest = min(nearest, length(off - way * along) - radii[part]);
	}
	return nearest;
}
