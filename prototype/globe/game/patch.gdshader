shader_type spatial;
render_mode cull_back;
// One region and the land around it. Its vertices move from the curved planet to the flat
// local map as `flatten` goes from 0 to 1.

uniform float flatten = 0.0;
uniform float appear = 0.0;
uniform vec3 sky : source_color;
// Scenery fades out between these distances from the middle, in metres.
uniform vec2 fade = vec2(210.0, 380.0);

varying vec2 place;

void vertex() {
	place = VERTEX.xz;
	VERTEX = mix(CUSTOM0.xyz, VERTEX, flatten);
}

void fragment() {
	// Dither in, so the detail does not pop.
	float grain = fract(52.9829189 * fract(dot(floor(FRAGCOORD.xy), vec2(0.06711056, 0.00583715))));
	if (grain >= appear) {
		discard;
	}
	vec3 facet = normalize(cross(dFdx(VERTEX), dFdy(VERTEX)));
	NORMAL = dot(facet, VIEW) < 0.0 ? -facet : facet;
	vec2 from_edge = abs(place) - 128.0;
	float outside = max(from_edge.x, from_edge.y);
	float line = 1.0 - min(abs(outside) / max(fwidth(outside) * 1.5, 0.6), 1.0);
	vec3 land = pow(COLOR.rgb, vec3(2.2)) * mix(1.0, 0.4, step(0.0, outside) * flatten);
	land = mix(land, vec3(0.7, 0.65, 0.55), line * 0.9);
	float haze = smoothstep(fade.x, fade.y, length(place)) * flatten;
	ALBEDO = land * (1.0 - haze);
	EMISSION = sky * haze;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
