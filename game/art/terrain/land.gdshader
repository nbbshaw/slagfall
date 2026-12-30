shader_type spatial;
// Draws every kind of ground on one mesh, in one draw call.
// The mesh must start at the region's corner, with 1 unit to 1 metre.

const int KINDS = 8;

// One pixel for each tile, holding its ground number.
uniform sampler2D ground_map : filter_nearest, repeat_disable;
// One layer for each ground number.
uniform sampler2DArray patterns : filter_linear_mipmap_anisotropic, repeat_enable;
uniform vec3 dark_colours[KINDS] : source_color;
uniform vec3 light_colours[KINDS] : source_color;
uniform vec3 grid_colour : source_color;
uniform float grid_strength : hint_range(0.0, 1.0) = 1.0;
uniform float tile_metres = 4.0;
uniform float pattern_metres = 64.0;

varying vec2 metres;

void vertex() {
	metres = VERTEX.xz;
}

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

void fragment() {
	vec2 uv = metres / pattern_metres;
	// Bend the borders, so that they do not follow the tiles.
	vec2 bend = zigzag(metres.yx * 0.057 + metres * 0.031) * 0.32 + zigzag(metres.yx * 0.143) * 0.14;
	vec2 at = metres / tile_metres - 0.5 + bend;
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

	vec3 colour = mix(dark_colours[first], light_colours[first], texture(patterns, vec3(uv, float(first))).r);
	vec3 other = mix(dark_colours[second], light_colours[second], texture(patterns, vec3(uv, float(second))).r);
	// A sharp border, softened over about one pixel of the screen.
	float blur = max(fwidth(at.x) + fwidth(at.y), 0.04);
	colour = mix(other, colour, 0.5 + 0.5 * smoothstep(0.0, blur, most - next));

	// A line around each tile, and a stronger one every eight.
	vec2 tile = metres / tile_metres;
	vec2 tile_blur = fwidth(tile);
	float line = max(grid(tile, tile_blur) * 0.35, grid(tile / 8.0, tile_blur / 8.0));
	ALBEDO = mix(colour, grid_colour, line * grid_strength);
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
