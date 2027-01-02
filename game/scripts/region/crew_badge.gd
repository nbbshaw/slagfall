class_name CrewBadge
extends MapLabel
## The number of a crew beside a small figure, on a dark badge that keeps its size at any
## zoom. It finds the crew from far away, where people are only a few pixels tall. Dark,
## because pale dots over the map are the puffs that show how hot metal is.

## In the label's own pixels.
const SIZE := Vector2(76.0, 44.0)
## How much wider it is while it holds a note of up to four signs, and for each one more.
const NOTE_WIDTH := 80.0
const SIGN_WIDTH := 17.0
## Room beside the words.
const ROUND_END := 24.0
## How much wider it is while the crew carries a charge, and where its mark stands.
const CHARGE_WIDTH := 20.0
## The same for the mark of its job, which stands after the number.
const JOB_WIDTH := 24.0
const CHARGE_AT := Vector2(40.0, 8.0)
## How many pixels of the picture make one of the label's own, to stay sharp on phones.
const SHARPNESS := 2.0
const DRAWING := """<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="44">
<rect x="2" y="2" width="%d" height="40" rx="10" fill="#%s" stroke="#%s" stroke-width="%d"/>%s
<circle cx="23" cy="15" r="6.5" fill="#%s"/><path d="M11 35v-3a10 9 0 0 1 24 0v3z" fill="#%s"/></svg>"""

## A few signs after the number, such as how many seconds the crew has left in acid fog.
var note := "":
	set(value):
		if note != value:
			note = value
			_write()

## Whether the crew carries a charge.
var has_charge := false:
	set(value):
		if has_charge != value:
			has_charge = value
			_write()

## What the crew is good at, or empty.
var job := "":
	set(value):
		if job != value:
			job = value
			_write()

## The pictures so far, by width, whether the crew waits for an order, whether it has a charge,
## its job and where the mark of that stands.
static var _pictures: Dictionary[Array, ImageTexture] = {}

var _id := 0
var _chosen := false
var _badge := Sprite3D.new()


func _init(id: int, height: float) -> void:
	super("", height)
	_id = id
	outline_size = 0
	hides_others = true
	_badge.billboard = billboard
	_badge.no_depth_test = true
	_badge.fixed_size = true
	_badge.render_priority = render_priority - 1
	add_child(_badge)
	choose(false)


func choose(on: bool) -> void:
	_chosen = on
	_write()


func _write() -> void:
	# The space is the room for the figure.
	text = "\u2003 " + ("\u2002 " if has_charge else "") + str(_id) + ("" if job.is_empty() else "\u2003") + ("" if note.is_empty() else "\u2002" + note)
	var on := _chosen
	var width := roundi(font_size_on_map().x)
	var job_at := _job_at(width)
	var picture := [width, on, has_charge, job, job_at]
	if picture not in _pictures:
		var line := (Palette.LAMP if on else Palette.HULL_LIGHT).to_html(false)
		var charge := '<g transform="translate(%d %d)">%s</g>' % [CHARGE_AT.x, CHARGE_AT.y,
				ChargeMark.drawing(Palette.LAMP)] if has_charge else ""
		if not job.is_empty():
			charge += '<g transform="translate(%d %d)">%s</g>' % [job_at, (SIZE.y - JobMark.SIZE.y) / 2.0, JobMark.drawing(job, Color(line))]
		var image := Image.new()
		image.load_svg_from_string(DRAWING % [width, width - 4, Palette.ASH_DARK.to_html(false), line, 4 if on else 2, charge, line, line], SHARPNESS)
		image.generate_mipmaps()
		_pictures[picture] = ImageTexture.create_from_image(image)
	_badge.texture = _pictures[picture]
	modulate = Palette.LAMP if on else Palette.HULL_LIGHT


## Right after the number. The words are in the middle of the badge.
func _job_at(width: int) -> int:
	if job.is_empty():
		return 0
	var drawn_with := font if font != null else ThemeDB.get_project_theme().default_font
	var wide := func(words: String) -> float: return drawn_with.get_string_size(words, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x
	return roundi((width - wide.call(text)) / 2.0 + wide.call(text.substr(0, text.find(str(_id)) + str(_id).length())) + 5.0)


func is_chosen() -> bool:
	return _chosen


func font_size_on_map() -> Vector2:
	# A number from 10 on is one sign longer.
	var wide := SIZE + Vector2(SIGN_WIDTH * (str(_id).length() - 1) + (CHARGE_WIDTH if has_charge else 0.0) + (JOB_WIDTH if not job.is_empty() else 0.0), 0.0)
	if note.is_empty():
		return wide
	# Some signs are wider than others.
	return Vector2(maxf(super().x + ROUND_END, wide.x + NOTE_WIDTH + SIGN_WIDTH * maxi(note.length() - 4, 0)), wide.y)


func fit_text() -> void:
	super()
	_badge.pixel_size = pixel_size / SHARPNESS


## Puts the badge where the words are now.
func follow() -> void:
	if _badge.offset != offset * SHARPNESS:
		_badge.offset = offset * SHARPNESS
