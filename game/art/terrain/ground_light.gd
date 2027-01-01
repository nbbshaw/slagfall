class_name GroundLight
extends SubViewport
## Shadows of what stands on the ground, the warm glow around hot metal, and craters. They are
## drawn from above into one small picture of the region, which LandMaterial lays over the ground.
##
## This follows slopes, never darkens a place twice and draws no model a second time. It draws
## again only when something has changed, and all shadows in one call.

## Towards the sun of region_screen.tscn. SUN in art-source/terrain.py is the same.
const SUN := Vector3(-0.75, 0.6, 0.28)
## The warm sunlight that belongs with textured ground and finished models. The plain map keeps
## its white light.
const SUN_COLOUR := Color("#ffe3c2")
const SUN_STRENGTH := 1.35
const PIXELS := 1024
## The shortest time between two drawings, in seconds. Nobody sees that a shadow is this late.
const REDRAW_SECONDS := 1.0 / 15.0

## With more craters than this, the oldest goes.
const MOST_CRATERS := 128
## How far a crater's rim reaches, counted from its middle to the crest of the rim.
const CRATER_FOOT := 1.4

static var _glow_picture: GradientTexture2D
static var _crater_picture: ImageTexture
## The corners of the simplest shape around each mesh.
static var _corners: Dictionary[Mesh, PackedVector3Array] = {}

var _metres: float
## The outline of each shadow, around the place where the thing stands, and that place.
var _outlines: Dictionary[Variant, PackedVector2Array] = {}
var _places: Dictionary[Variant, Transform3D] = {}
var _meshes: Dictionary[Variant, Mesh] = {}
var _shadows := Node2D.new()
var _craters := Node2D.new()
## The middle of each crater and how far the crest of its rim is from there.
var _pits: Array[Vector3] = []
var _glows: Dictionary[Variant, Sprite2D] = {}
var _adding := CanvasItemMaterial.new()
var _changed := true
var _since_drawn := REDRAW_SECONDS


func _init(metres: float) -> void:
	_metres = metres
	size = Vector2i(PIXELS, PIXELS)
	transparent_bg = true
	disable_3d = true
	gui_disable_input = true
	render_target_update_mode = UPDATE_DISABLED
	_adding.blend_mode = CanvasItemMaterial.BLEND_MODE_ADD
	_shadows.material = _adding
	_shadows.draw.connect(_draw_shadows)
	add_child(_shadows)
	_craters.material = _adding
	_craters.draw.connect(_draw_craters)
	add_child(_craters)


func _ready() -> void:
	canvas_transform = Transform2D.IDENTITY.scaled(Vector2.ONE * PIXELS / _metres)


func _process(seconds: float) -> void:
	_since_drawn += seconds
	if _changed and _since_drawn >= REDRAW_SECONDS:
		_changed = false
		_since_drawn = 0.0
		_shadows.queue_redraw()
		render_target_update_mode = UPDATE_ONCE


## Lays this picture over the ground that `material` draws.
func shine_on(material: ShaderMaterial) -> void:
	material.set_shader_parameter("light_map", get_texture())
	material.set_shader_parameter("light_map_metres", _metres)
	material.set_shader_parameter("glow_colour", Palette.shown(Palette.SLAG))
	material.set_shader_parameter("crater_floor", Palette.ASH_DARK)
	material.set_shader_parameter("crater_rim", Palette.ASH_LIGHT)
	material.set_shader_parameter("sun_way", Vector2(SUN.x, SUN.z).normalized())


static func warm(sun: DirectionalLight3D) -> void:
	sun.light_color = SUN_COLOUR
	sun.light_energy = SUN_STRENGTH


## Draws or moves the shadow of `mesh`, standing at `place`. `id` may be anything that names it.
func show_shadow(id: Variant, mesh: Mesh, place: Transform3D) -> void:
	var before: Transform3D = _places.get(id, Transform3D())
	var same: bool = _meshes.get(id) == mesh
	if same and place.is_equal_approx(before):
		return
	if not same or not place.basis.is_equal_approx(before.basis):
		_outlines[id] = _outline(mesh, place.basis)
	_places[id] = place
	_meshes[id] = mesh
	_changed = true


## Draws or changes the glow of metal at `at`. Heat goes from 3, just landed, to 0, cold.
func show_glow(id: Variant, at: Vector3, radius: float, heat: int) -> void:
	if id not in _glows:
		_glows[id] = Sprite2D.new()
		_glows[id].texture = _glow()
		_glows[id].material = _adding
		add_child(_glows[id])
	var drawn := _glows[id]
	var before := [drawn.position, drawn.scale, drawn.modulate]
	drawn.position = Vector2(at.x, at.z)
	drawn.scale = Vector2.ONE * 2.0 * radius / _glow().width
	drawn.modulate = Color(0.0, heat / 3.0, 0.0)
	if before != [drawn.position, drawn.scale, drawn.modulate]:
		_changed = true


## Adds a crater that stays. `radius` is from its middle to the crest of its rim.
func add_crater(at: Vector3, radius: float) -> void:
	_pits.append(Vector3(at.x, at.z, radius))
	if _pits.size() > MOST_CRATERS:
		_pits.pop_front()
	_craters.queue_redraw()
	_changed = true


## Forgets the shadow and the glow of one thing.
func forget(id: Variant) -> void:
	_changed = _changed or id in _places or id in _glows
	_places.erase(id)
	_meshes.erase(id)
	_outlines.erase(id)
	if id in _glows:
		_glows[id].queue_free()
		_glows.erase(id)


## Forgets everything, for a new run.
func clear() -> void:
	for id in _places.keys() + _glows.keys():
		forget(id)
	_pits.clear()
	_craters.queue_redraw()
	_changed = true


## Every shadow as one set of triangles.
func _draw_shadows() -> void:
	var points := PackedVector2Array()
	var corners := PackedInt32Array()
	for id in _places:
		var at := Vector2(_places[id].origin.x, _places[id].origin.z)
		var first := points.size()
		var outline := _outlines[id]
		for point in outline:
			points.append(at + point)
		for next in range(1, outline.size() - 1):
			corners.append_array([first, first + next, first + next + 1])
	if not corners.is_empty():
		RenderingServer.canvas_item_add_triangle_array(_shadows.get_canvas_item(), corners, points, [Color.RED])


func _draw_craters() -> void:
	for pit in _pits:
		# Each is turned another way, so that no two look the same.
		_craters.draw_set_transform(Vector2(pit.x, pit.y), pit.x * 7.0 + pit.y, Vector2.ONE * pit.z * CRATER_FOOT)
		_craters.draw_texture_rect(_crater(), Rect2(-1.0, -1.0, 2.0, 2.0), false)


static func _outline(mesh: Mesh, turned: Basis) -> PackedVector2Array:
	if mesh not in _corners:
		# Not simplified, because that takes long enough to freeze the game for a moment.
		_corners[mesh] = mesh.create_convex_shape(true, false).points
	var fallen := PackedVector2Array()
	for corner in _corners[mesh]:
		var at := turned * corner
		# How far above the ground it stands says how far away its shadow falls.
		var away := maxf(at.y, 0.0) / SUN.y
		fallen.append(Vector2(at.x - SUN.x * away, at.z - SUN.z * away))
	var outline := Geometry2D.convex_hull(fallen)
	# The last point of a hull is the first one again.
	outline.remove_at(outline.size() - 1)
	return outline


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


## Blue, and deepest in the middle: 1 on the floor, 0.45 at the crest of the rim (CREST in
## land.gdshader) and 0 at the foot, with an uneven edge.
static func _crater() -> ImageTexture:
	if _crater_picture == null:
		var noise := FastNoiseLite.new()
		noise.frequency = 0.45
		const SIDE := 64
		var picture := Image.create_empty(SIDE, SIDE, false, Image.FORMAT_RGB8)
		for y in SIDE:
			for x in SIDE:
				var at := (Vector2(x, y) + Vector2(0.5, 0.5)) * 2.0 / SIDE - Vector2.ONE
				var way := at.normalized() * 2.0
				var out := at.length() * CRATER_FOOT * (1.0 + 0.22 * noise.get_noise_2d(way.x, way.y))
				var deep := remap(out, 1.0, 1.3, 0.45, 0.0) if out > 1.0 else remap(out, 0.7, 1.0, 1.0, 0.45)
				picture.set_pixel(x, y, Color(0.0, 0.0, clampf(deep, 0.0, 1.0) if at.length() < 0.97 else 0.0))
		_crater_picture = ImageTexture.create_from_image(picture)
	return _crater_picture
