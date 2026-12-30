class_name CrewBadge
extends MapLabel
## The number of a crew beside a small figure, on a dark badge that keeps its size at any
## zoom. It finds the crew from far away, where people are only a few pixels tall. Dark,
## because pale dots over the map are the puffs that show how hot metal is.

## In the label's own pixels.
const SIZE := Vector2(76.0, 44.0)
## How many pixels of the picture make one of the label's own, to stay sharp on phones.
const SHARPNESS := 2.0
const DRAWING := """<svg xmlns="http://www.w3.org/2000/svg" width="76" height="44">
<rect x="2" y="2" width="72" height="40" rx="10" fill="#%s" stroke="#%s" stroke-width="%d"/>
<circle cx="23" cy="15" r="6.5" fill="#%s"/><path d="M11 35v-3a10 9 0 0 1 24 0v3z" fill="#%s"/></svg>"""

## The picture for a crew that waits for an order, and for the others.
static var _pictures: Dictionary[bool, ImageTexture] = {}

var _badge := Sprite3D.new()


func _init(id: int, height: float) -> void:
	# The space is the room for the figure.
	super("\u2003 %d" % id, height)
	outline_size = 0
	hides_others = true
	_badge.billboard = billboard
	_badge.no_depth_test = true
	_badge.fixed_size = true
	_badge.render_priority = render_priority - 1
	add_child(_badge)
	choose(false)


func choose(on: bool) -> void:
	if on not in _pictures:
		var line := (Palette.LAMP if on else Palette.HULL_LIGHT).to_html(false)
		var image := Image.new()
		image.load_svg_from_string(DRAWING % [Palette.ASH_DARK.to_html(false), line, 4 if on else 2, line, line], SHARPNESS)
		image.generate_mipmaps()
		_pictures[on] = ImageTexture.create_from_image(image)
	_badge.texture = _pictures[on]
	modulate = Palette.LAMP if on else Palette.HULL_LIGHT


func is_chosen() -> bool:
	return _badge.texture == _pictures.get(true)


func font_size_on_map() -> Vector2:
	return SIZE


func fit_text() -> void:
	super()
	_badge.pixel_size = pixel_size / SHARPNESS


## Puts the badge where the words are now.
func follow() -> void:
	if _badge.offset != offset * SHARPNESS:
		_badge.offset = offset * SHARPNESS
