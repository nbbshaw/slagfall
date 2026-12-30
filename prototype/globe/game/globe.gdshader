shader_type spatial;
render_mode cull_back;
// The whole planet. Land under the open region sinks, so that its detailed patch shows.

uniform vec3 focus = vec3(0.0, 1.0, 0.0);
uniform float hole_inner = 0.0;
uniform float hole_outer = 0.1;
uniform float sink = 0.0;
uniform vec3 sky : source_color;
uniform float haze = 0.0;

void vertex() {
	vec3 out_dir = normalize(VERTEX);
	float away = acos(clamp(dot(out_dir, focus), -1.0, 1.0));
	VERTEX -= out_dir * sink * (1.0 - smoothstep(hole_inner, hole_outer, away));
}

void fragment() {
	vec3 facet = normalize(cross(dFdx(VERTEX), dFdy(VERTEX)));
	NORMAL = dot(facet, VIEW) < 0.0 ? -facet : facet;
	vec2 edge = abs(fract(UV - 0.5) - 0.5) / max(fwidth(UV), vec2(0.00001));
	float line = 1.0 - min(min(edge.x, edge.y) / 1.3, 1.0);
	vec3 land = mix(pow(COLOR.rgb, vec3(2.2)), vec3(0.012, 0.018, 0.024), line * 0.55);
	ALBEDO = mix(land, vec3(0.0), haze);
	EMISSION = sky * haze;
	ROUGHNESS = 1.0;
	SPECULAR = 0.0;
}
