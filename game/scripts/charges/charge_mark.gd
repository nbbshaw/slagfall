class_name ChargeMark
## The small picture of a charge, a stick with a burning fuse, for a crew's badge and its button.

const SIZE := Vector2(14.0, 26.0)
## In a picture of that size.
const PARTS := """<rect x="2" y="10" width="10" height="15" rx="2" fill="#%s"/><path d="M2 15h10M2 20h10" stroke="#%s" stroke-width="2"/>
<path d="M7 10c0-4 1-5 3-6" stroke="#%s" stroke-width="2" fill="none"/><circle cx="11" cy="3.5" r="2.5" fill="#%s"/>"""

## A dark edge, so that it also stands out on the bright button of a chosen crew.
const EDGE := """<g stroke="#%s" stroke-width="4" fill="none"><rect x="2" y="10" width="10" height="15" rx="2"/>
<path d="M7 10c0-4 1-5 3-6" stroke-width="6"/><circle cx="11" cy="3.5" r="2.5"/></g>"""

static var _picture: ImageTexture


## The parts of the drawing, to go into a larger one.
static func drawing(colour: Color) -> String:
	var bright := colour.to_html(false)
	return PARTS % [bright, Palette.ASH_DARK.to_html(false), bright, bright]


## With the edge, for a button.
static func picture() -> ImageTexture:
	if _picture == null:
		var image := Image.new()
		image.load_svg_from_string("""<svg xmlns="http://www.w3.org/2000/svg" width="18" height="30" viewBox="-2 -2 18 30">%s</svg>""" % (
				EDGE % Palette.ASH_DARK.to_html(false) + drawing(Palette.LAMP)), 3.0)
		_picture = ImageTexture.create_from_image(image)
	return _picture
