// The look of the ground, shared by every shader that draws land. LandMaterial sets the values.
// Include it after `const int KINDS`, the number of kinds of ground.

// One pixel for each tile, holding its ground number.
uniform sampler2D ground_map : filter_nearest, repeat_disable;
// One layer for each ground number.
uniform sampler2DArray patterns : filter_linear_mipmap_anisotropic, repeat_enable;
uniform vec3 dark_colours[KINDS] : source_color;
uniform vec3 light_colours[KINDS] : source_color;
// One pixel for each tile, holding its fall risk. Without it, no shelter is marked.
uniform sampler2D fall_risk_map : filter_nearest, repeat_disable, hint_default_white;
// Ground with this fall risk or less is sheltered.
uniform float sheltered_risk = 48.0;
uniform float shelter_shade : hint_range(0.0, 1.0) = 0.42;
uniform vec3 shelter_edge_colour : source_color;
uniform vec3 grid_colour : source_color;
uniform float grid_strength : hint_range(0.0, 1.0) = 1.0;
// The place of the map's first corner, in metres.
uniform vec2 map_start = vec2(0.0);
uniform float tile_metres = 4.0;
uniform float pattern_metres = 64.0;
// How much of the patterns is drawn at a larger size, for land seen from far away.
uniform float coarse : hint_range(0.0, 1.0) = 0.0;
uniform float coarse_metres = 256.0;

int kind_at(ivec2 tile) {
	tile = clamp(tile, ivec2(0), textureSize(ground_map, 0) - 1);
	int kind = int(texelFetch(ground_map, tile, 0).r * 255.0 + 0.5);
	// The land format says to show unknown ground as dust.
	return kind < KINDS ? kind : 0;
}

vec2 zigzag(vec2 at) {
	return abs(fract(at) - 0.5) * 4.0 - 1.0;
}

float grid(vec2 at, vec2 blur) {
	vec2 edge = abs(fract(at - 0.5) - 0.5) / max(blur, vec2(0.0001));
	// Fade out where lines would be closer together than pixels.
	return (1.0 - min(min(edge.x, edge.y), 1.0)) * (1.0 - smoothstep(0.2, 0.6, max(blur.x, blur.y)));
}

vec3 kind_colour(int kind, vec2 metres) {
	float shade = texture(patterns, vec3(metres / pattern_metres, float(kind))).r;
	if (coarse > 0.0) {
		shade = mix(shade, texture(patterns, vec3(metres / coarse_metres, float(kind))).r, coarse);
	}
	return mix(dark_colours[kind], light_colours[kind], shade);
}

// Bends borders by part of a tile, so that they do not follow the tiles.
vec2 border_bend(vec2 metres) {
	return zigzag(metres.yx * 0.057 + metres * 0.031) * 0.32 + zigzag(metres.yx * 0.143) * 0.14;
}

float risk_at(ivec2 tile) {
	tile = clamp(tile, ivec2(0), textureSize(fall_risk_map, 0) - 1);
	return texelFetch(fall_risk_map, tile, 0).r * 255.0;
}

// Darkens sheltered ground, with a line around it. A still darker rim follows the line on the
// inside, like the shadow of a ledge, to show which side is the sheltered one.
vec3 with_shelter(vec3 colour, vec2 metres) {
	vec2 at = (metres - map_start) / tile_metres - 0.5 + border_bend(metres) * 0.5;
	ivec2 corner = ivec2(floor(at));
	vec2 part = fract(at);
	float a = risk_at(corner);
	float b = risk_at(corner + ivec2(1, 0));
	float c = risk_at(corner + ivec2(0, 1));
	float d = risk_at(corner + ivec2(1, 1));
	float risk = mix(mix(a, b, part.x), mix(c, d, part.x), part.y);
	vec2 slope = vec2(mix(b - a, d - c, part.y), mix(c - a, d - b, part.x));
	// Tiles inside the edge. Where the risk hardly changes, the line must not spread out.
	float inside = (sheltered_risk + 0.5 - risk) / max(length(slope), 6.0);
	float blur = max(fwidth(at.x), fwidth(at.y));
	colour *= mix(1.0, shelter_shade, smoothstep(-blur, blur, inside));
	colour *= mix(1.0, 0.4, smoothstep(-blur, blur, inside) * (1.0 - smoothstep(0.64 - blur, 0.64 + blur, inside)));
	// The line lies wholly inside, so that a tile just short of sheltered never gets one.
	float width = max(0.18, 2.0 * blur);
	float line = smoothstep(-blur, blur, inside) * (1.0 - smoothstep(width, width + blur, inside));
	return mix(colour, shelter_edge_colour, line);
}

// The colour of the ground at a place, measured in metres.
vec3 land_look(vec2 metres) {
	vec2 bend = border_bend(metres);
	vec2 at = (metres - map_start) / tile_metres - 0.5 + bend;
	ivec2 corner = ivec2(floor(at));
	vec2 part = fract(at);

	// The four nearest tiles, and how much of each kind they add up to.
	ivec4 kinds = ivec4(
		kind_at(corner),
		kind_at(corner + ivec2(1, 0)),
		kind_at(corner + ivec2(0, 1)),
		kind_at(corner + ivec2(1, 1))
	);
	vec4 shares = vec4((1.0 - part.x) * (1.0 - part.y), part.x * (1.0 - part.y), (1.0 - part.x) * part.y, part.x * part.y);
	int first = kinds.x;
	int second = kinds.x;
	float most = 0.0;
	float next = 0.0;
	for (int i = 0; i < 4; i++) {
		float amount = dot(shares, vec4(equal(kinds, ivec4(kinds[i]))));
		if (kinds[i] == first) {
			most = amount;
		} else if (amount > most) {
			second = first;
			next = most;
			first = kinds[i];
			most = amount;
		} else if (amount > next) {
			second = kinds[i];
			next = amount;
		}
	}

	vec3 colour = kind_colour(first, metres);
	vec3 other = kind_colour(second, metres);
	// A sharp border, softened over about one pixel of the screen.
	float blur = max(fwidth(at.x) + fwidth(at.y), 0.04);
	colour = mix(other, colour, 0.5 + 0.5 * smoothstep(0.0, blur, most - next));
	return colour;
}

// The tile grid at a place, from 0 for none to 1.
float land_grid(vec2 metres) {
	// A line around each tile, and a stronger one every eight.
	vec2 tile = metres / tile_metres;
	vec2 tile_blur = fwidth(tile);
	float line = max(grid(tile, tile_blur) * 0.35, grid(tile / 8.0, tile_blur / 8.0));
	return line * grid_strength;
}
