class_name ZoneRing
extends MeshInstance3D
## The ring round a place where slag may land or do harm. In a gale it is drawn out along the wind,
## to hold every place that the slag may be carried to.

const SHADER := preload("res://scenes/region/zone.gdshader")
## Between the dots of a rough area, in metres.
const DOTS_APART := 3.0
const HIDDEN_SHADER := preload("res://scenes/region/land/zone_behind.gdshader")


## `from` and `to` are the middles of its two ends, the same place without a gale. `radius` is in
## metres, and `thickness` a share of it. `rough` draws an area in which slag lands somewhere. Put it
## at `middle` of the two.
func _init(from: Vector3, to: Vector3, radius: float, thickness: float, dashed: bool, rough := false) -> void:
	var stretch := Vector2(to.x - from.x, to.z - from.z) / 2.0
	var half_width := radius + maxf(absf(stretch.x), absf(stretch.y))
	var plane := PlaneMesh.new()
	plane.size = Vector2.ONE * 2.0 * half_width
	var material := ShaderMaterial.new()
	material.shader = SHADER
	material.set_shader_parameter("stripe_colour", Palette.shown(Palette.DANGER))
	material.set_shader_parameter("edge_colour", Palette.ASH_DARK)
	material.set_shader_parameter("thickness", thickness)
	material.set_shader_parameter("dashed", dashed)
	material.set_shader_parameter("dots", radius / DOTS_APART if rough else 0.0)
	material.set_shader_parameter("speed", 0.0 if Motion.reduced else 0.5)
	material.set_shader_parameter("stretch", stretch / radius)
	material.set_shader_parameter("drawn_to", half_width / radius)
	plane.material = material
	mesh = plane
	if Ground.land != null:
		mesh = Ground.land.patch(middle(from, to), half_width, 0.0)
		material_override = material
		var behind := ShaderMaterial.new()
		behind.shader = HIDDEN_SHADER
		for part: String in ["stripe_colour", "thickness", "dashed", "dots", "stretch", "drawn_to"]:
			behind.set_shader_parameter(part, material.get_shader_parameter(part))
		material.next_pass = behind


## Draws it over the rough areas, which lie on the same ground.
func put_on_top() -> void:
	(material_override if material_override != null else mesh.surface_get_material(0)).render_priority = 1


## Halfway between two places, on the ground.
static func middle(from: Vector3, to: Vector3) -> Vector3:
	if from == to:
		return from
	return Ground.to_world(roundi((from.x + to.x) / 2.0 * Ground.UNITS_PER_METRE), roundi((from.z + to.z) / 2.0 * Ground.UNITS_PER_METRE))
