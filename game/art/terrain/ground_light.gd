class_name GroundLight
extends SubViewport
## Shadows of what stands on the ground, and the warm glow around hot metal. They are drawn from
## above into one small picture of the region, which LandMaterial lays over the ground.
##
## This follows slopes, never darkens a place twice and draws no model a second time. It draws
## again only when something has changed.

## Towards the sun of region_screen.tscn. SUN in art-source/terrain.py is the same.
const SUN := Vector3(-0.75, 0.6, 0.28)
const PIXELS := 1024

static var _glow_picture: GradientTexture2D
## The corners of the simplest shape around each mesh.
static var _corners: Dictionary[Mesh, PackedVector3Array] = {}

var _metres: float
var _shadows: Dictionary[Variant, Polygon2D] = {}
var _glows: Dictionary[Variant, Sprite2D] = {}
var _adding := CanvasItemMaterial.new()


func _init(metres: float) -> void:
	_metres = metres
	size = Vector2i(PIXELS, PIXELS)
	transparent_bg = true
	disable_3d = true
	gui_disable_input = true
	render_target_update_mode = UPDATE_ONCE
	_adding.blend_mode = CanvasItemMaterial.BLEND_MODE_ADD


func _ready() -> void:
	canvas_transform = Transform2D.IDENTITY.scaled(Vector2.ONE * PIXELS / _metres)


## Lays this picture over the ground that `material` draws.
func shine_on(material: ShaderMaterial) -> void:
	material.set_shader_parameter("light_map", get_texture())
	material.set_shader_parameter("light_map_metres", _metres)
	material.set_shader_parameter("glow_colour", Palette.shown(Palette.SLAG))


## Draws or moves the shadow of `mesh`, standing at `place`. `id` may be anything that names it.
func show_shadow(id: Variant, mesh: Mesh, place: Transform3D) -> void:
	if mesh not in _corners:
		_corners[mesh] = mesh.create_convex_shape(true, true).points
	var fallen := PackedVector2Array()
	for corner in _corners[mesh]:
		var at := place * corner
		# How far above the ground it stands says how far away its shadow falls.
		var away := maxf(at.y - place.origin.y, 0.0) / SUN.y
		fallen.append(Vector2(at.x - SUN.x * away, at.z - SUN.z * away))
	if id not in _shadows:
		_shadows[id] = Polygon2D.new()
		_shadows[id].color = Color(1.0, 0.0, 0.0)
		_shadows[id].material = _adding
		add_child(_shadows[id])
	_shadows[id].polygon = Geometry2D.convex_hull(fallen)
	render_target_update_mode = UPDATE_ONCE


## Draws or changes the glow of metal at `at`. Heat goes from 3, just landed, to 0, cold.
func show_glow(id: Variant, at: Vector3, radius: float, heat: int) -> void:
	if id not in _glows:
		_glows[id] = Sprite2D.new()
		_glows[id].texture = _glow()
		_glows[id].material = _adding
		add_child(_glows[id])
	_glows[id].position = Vector2(at.x, at.z)
	_glows[id].scale = Vector2.ONE * 2.0 * radius / _glow().width
	_glows[id].modulate = Color(0.0, heat / 3.0, 0.0)
	render_target_update_mode = UPDATE_ONCE


## Forgets the shadow and the glow of one thing.
func forget(id: Variant) -> void:
	for drawn: Dictionary in [_shadows, _glows]:
		if id in drawn:
			drawn[id].queue_free()
			drawn.erase(id)
			render_target_update_mode = UPDATE_ONCE


static func _glow() -> GradientTexture2D:
	if _glow_picture == null:
		_glow_picture = GradientTexture2D.new()
		_glow_picture.width = 64
		_glow_picture.height = 64
		_glow_picture.fill = GradientTexture2D.FILL_RADIAL
		_glow_picture.fill_from = Vector2(0.5, 0.5)
		_glow_picture.fill_to = Vector2(1.0, 0.5)
		_glow_picture.gradient = Gradient.new()
		_glow_picture.gradient.offsets = [0.0, 0.25, 0.55, 1.0]
		_glow_picture.gradient.colors = [Color.WHITE, Color(1, 1, 1, 0.75), Color(1, 1, 1, 0.25), Color(1, 1, 1, 0)]
	return _glow_picture
