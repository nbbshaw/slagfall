shader_type spatial;
// The one material of every model. The colour comes from the palette, and the surface over it
// from surface.png: joints, bumps, dirt and chipped paint. See art-source/README.md.

uniform sampler2D palette : source_color, filter_nearest;
uniform sampler2D glow : source_color, filter_nearest;
uniform sampler2DArray surface : filter_linear_mipmap, repeat_enable, hint_default_white;
// Parts with a meaning, and lamps, have no surface.
const float PLAIN = 0.95;

void fragment() {
	vec3 paint = texture(palette, UV).rgb;
	vec4 cover = texture(surface, vec3(UV2, min(round(COLOR.b * 5.0), 4.0)));
	float covered = step(COLOR.b, PLAIN);
	float light = mix(1.0, COLOR.r, covered);
	// Paint wears off along edges first, and there bare metal shows.
	float bare = max(cover.a, COLOR.g * 0.7) * covered;
	// Soot darkens the paint, but not the bare metal.
	paint *= mix(1.0, (0.5 + cover.b) * COLOR.a, covered);
	paint = mix(paint, paint * 0.6 + vec3(0.23, 0.21, 0.18), bare);
	vec3 shine = texture(glow, UV).rgb;
	// What gives off light shows its exact colour, because the colour of slag tells its heat.
	float dull = step(max(shine.r, max(shine.g, shine.b)), 0.01);
	ALBEDO = paint * mix(0.4, 1.2, light) * dull;
	SPECULAR = 0.5 * dull;
	AO = light;
	NORMAL_MAP = mix(vec3(0.5, 0.5, 1.0), vec3(cover.rg, 1.0), covered);
	ROUGHNESS = mix(0.75, 0.42, bare);
	METALLIC = bare * 0.5;
	EMISSION = shine;
}
