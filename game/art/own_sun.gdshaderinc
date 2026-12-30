// The sun and the sky's light, worked out by the material itself. Leaves out Godot's own
// lighting code, which a graphics driver compiles again for every lit material.
// Same formulas as Godot's: Burley for dull light, GGX for shine.

const vec3 SUN_WAY = vec3(-0.7497, 0.5997, 0.2797);
uniform vec3 sun_colour : source_color = vec3(1.0, 0.89, 0.761);
const float SUN_ENERGY = 1.35;
const float SKY = 0.5;

float fifth_power(float base) {
	float square = base * base;
	return square * square * base;
}

// All in view space. `to_eye` is Godot's VIEW.
vec3 sunlit(vec3 paint, vec3 normal, vec3 to_eye, vec3 sun, float rough, float specular, float metal, float ao) {
	float facing = clamp(dot(normal, sun), 0.0, 1.0);
	float seen = max(dot(normal, to_eye), 0.0001);
	vec3 between = normalize(to_eye + sun);
	float sun_half = clamp(dot(sun, between), 0.0, 1.0);
	float rim = 2.0 * sun_half * sun_half * rough - 0.5;
	float dull = facing * (1.0 + rim * fifth_power(1.0 - seen)) * (1.0 + rim * fifth_power(1.0 - facing));
	vec3 lit = paint * (1.0 - metal) * (SKY * ao + SUN_ENERGY * dull * sun_colour);
	float alpha = rough * rough;
	float near_half = clamp(dot(normal, between), 0.0, 1.0);
	float spread = alpha / (1.0 - near_half * near_half + (near_half * alpha) * (near_half * alpha));
	float gather = 0.5 / mix(2.0 * facing * seen, facing + seen, alpha);
	vec3 mirror = mix(vec3(0.16 * specular * specular), paint, metal);
	vec3 shine = mix(mirror, vec3(clamp(50.0 * mirror.g, metal, 1.0)), fifth_power(1.0 - sun_half));
	return lit + facing * spread * spread * gather * shine * SUN_ENERGY * sun_colour;
}
