// The shape of a landing zone: a circle, or in a gale a circle drawn out along the wind.

/// From the middle of the shape to the middle of the circle at its far end, in radii of the circle.
uniform vec2 stretch = vec2(0.0);
/// Half the width of what this is drawn on, in the same radii.
uniform float drawn_to = 1.0;

/// How far a place is from the middle line, in radii, and how far it is round the shape, from 0 to 1.
vec2 round_strip(vec2 uv, out float times_longer) {
	vec2 at = (uv * 2.0 - 1.0) * drawn_to;
	float half_length = length(stretch);
	times_longer = 1.0;
	if (half_length == 0.0) {
		return vec2(length(at), atan(at.y, at.x) / TAU);
	}
	vec2 wind = stretch / half_length;
	vec2 local = vec2(dot(at, wind), wind.x * at.y - wind.y * at.x);
	float along = clamp(local.x, -half_length, half_length);
	vec2 off = vec2(local.x - along, local.y);
	float turn = atan(off.y, off.x);
	float way = turn < 0.0 ? turn + TAU + 3.0 * half_length + along : turn + half_length - along;
	float whole = TAU + 4.0 * half_length;
	times_longer = whole / TAU;
	return vec2(length(off), way / whole);
}
