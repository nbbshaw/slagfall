shader_type spatial;
render_mode unshaded, cull_disabled, shadows_disabled, skip_vertex_transform;
// A ring or disc on a patch of land. UV runs from 0 to 1 across the circle.

uniform vec4 colour : source_color;
// The inner edge of the ring as a share of the radius. 0 draws a disc.
uniform float inner = 0.0;
// Where the patch lies in the world. It is made at its final size, whatever its node's scale is.
uniform vec3 centre;

void vertex() {
	VERTEX = (VIEW_MATRIX * vec4(VERTEX + centre, 1.0)).xyz;
}

void fragment() {
	float radius = length(UV * 2.0 - 1.0);
	float blur = max(fwidth(radius), 0.001);
	float shape = clamp((1.0 - radius) / blur + 0.5, 0.0, 1.0);
	if (inner > 0.0) {
		shape *= clamp((radius - inner) / blur + 0.5, 0.0, 1.0);
	}
	ALBEDO = colour.rgb;
	// ALPHA starts at what the node's transparency leaves.
	ALPHA *= colour.a * shape;
}
