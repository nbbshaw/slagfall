shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled;
// Marks of weather that lie on the ground. They are solid, so a phone draws each pixel once.

const int MOST_CLEAR = 16;
const int MOST_OUTLINES = 16;

uniform vec3 colour : source_color;
// Circles without fog: x, z, radius, unused.
uniform vec4 clear_circles[MOST_CLEAR];
uniform int clear_count = 0;
// Outlines that no mark may lie across: x, z, radius, unused.
uniform vec4 outline_circles[MOST_OUTLINES];
// Where the middle of each may move to, which draws the outline out: x and z of the way there.
uniform vec4 outline_ways[MOST_OUTLINES];
uniform int outline_count = 0;
// The map's first and last corner, in metres.
uniform vec4 map_edges;
// How far the weather has come in from the map's edge, in metres. Below 0 it waits outside.
uniform float reach = 0.0;
// How far marks drift to each side, in metres.
uniform float drift = 0.0;
// How far marks travel along their own x before they start again, in metres, and how fast.
uniform float travel = 0.0;
uniform float speed = 3.0;

// The height of the ground in the middle of each tile, in metres. Unused on flat ground.
uniform sampler2D heights : filter_nearest, repeat_disable;
uniform bool on_land = false;
uniform float tile_metres = 4.0;

float middle_height(ivec2 tile) {
	return texelFetch(heights, clamp(tile, ivec2(0), textureSize(heights, 0) - 1), 0).r;
}

// The same two triangles to a cell as the land's mesh, so that wisps follow it exactly.
float height_at(vec2 metres) {
	vec2 at = clamp(metres / tile_metres - 0.5, vec2(0.0), vec2(textureSize(heights, 0) - 1));
	ivec2 cell = ivec2(at);
	vec2 part = at - vec2(cell);
	float right = middle_height(cell + ivec2(1, 0));
	float below = middle_height(cell + ivec2(0, 1));
	if (part.x + part.y <= 1.0) {
		float corner = middle_height(cell);
		return corner + part.x * (right - corner) + part.y * (below - corner);
	}
	float corner = middle_height(cell + ivec2(1, 1));
	return corner + (1.0 - part.x) * (below - corner) + (1.0 - part.y) * (right - corner);
}

void vertex() {
	vec3 middle = MODEL_MATRIX[3].xyz;
	vec2 inside = min(middle.xz - map_edges.xy, map_edges.zw - middle.xz);
	float size = smoothstep(0.0, 12.0, reach - min(inside.x, inside.y));
	float along = sin(TIME * 0.35 + INSTANCE_CUSTOM.x * TAU) * drift;
	if (travel > 0.0) {
		float part = fract(TIME * speed / travel + INSTANCE_CUSTOM.x);
		along = (part - 0.5) * travel;
		size *= smoothstep(0.0, 0.15, part) * smoothstep(0.0, 0.15, 1.0 - part);
	}
	vec2 now = middle.xz + normalize(MODEL_MATRIX[0].xz) * along;
	for (int i = 0; i < clear_count; i++) {
		// A wisp is up to 5 metres long to each side, and must not reach into the circle.
		float outside = distance(middle.xz, clear_circles[i].xy) - clear_circles[i].z - drift;
		size *= smoothstep(2.0, 6.0, outside);
	}
	for (int i = 0; i < outline_count; i++) {
		vec2 from = now - outline_circles[i].xy;
		vec2 way = outline_ways[i].xy;
		from -= way * clamp(dot(from, way) / max(dot(way, way), 0.001), 0.0, 1.0);
		float away = abs(length(from) - outline_circles[i].z);
		size *= smoothstep(2.0, 6.0, away);
	}
	VERTEX *= size;
	VERTEX.x += along * size;
	if (on_land) {
		VERTEX.y += height_at((MODEL_MATRIX * vec4(VERTEX, 1.0)).xz);
	}
}

void fragment() {
	ALBEDO = colour;
}
