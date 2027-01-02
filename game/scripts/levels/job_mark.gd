class_name JobMark
## The small picture of a specialist's job, for a crew's badge and its button: a pickaxe for those who
## gather, and a wrench for those who build.

const SIZE := Vector2(20.0, 20.0)
## In a picture of that size.
const PARTS := {
	"gatherer": """<path d="M10 4v15" stroke="#%s" stroke-width="3" fill="none"/><path d="M1 9q9-9 18 0" stroke="#%s" stroke-width="3.4" fill="none"/>""",
	"builder": """<path d="M3 17l8-8" stroke="#%s" stroke-width="4" fill="none"/><path d="M17.500 5.500a5 5 0 1 1-4-4" stroke="#%s" stroke-width="3.400" fill="none"/>""",
}

static var _pictures: Dictionary[String, ImageTexture] = {}


## The parts of the drawing, to go into a larger one.
static func drawing(job: String, colour: Color) -> String:
	var bright := colour.to_html(false)
	return PARTS[job] % [bright, bright]


## For a button.
static func picture(job: String) -> ImageTexture:
	if job not in _pictures:
		var image := Image.new()
		image.load_svg_from_string("""<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20">%s</svg>""" % drawing(job, Color.WHITE), 4.0)
		image.generate_mipmaps()
		_pictures[job] = ImageTexture.create_from_image(image)
	return _pictures[job]


## How wide it is on a button, with the gap beside it.
static func room(crew: Dictionary) -> float:
	return (SIZE.x + 3.0) * minf(TextSize.factor, 1.4) if crew.has("specialist") else 0.0
