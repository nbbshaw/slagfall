class_name RigBadge
extends CrewBadge
## The number of a guard rig beside a small picture of one. Square, where a crew's badge is round,
## so that the two differ by shape. Green while it is chosen, with a bar once it is damaged, and with
## a warning sign while slag may hurt it where it stands.

const RIG_SIZE := Vector2(72.0, 44.0)
## The bar for health shows this many steps, so that only a few pictures are made.
const PARTS := 8
const RIG_DRAWING := """<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="44">
<rect x="2" y="2" width="%d" height="40" fill="#%s" stroke="#%s" stroke-width="%d"/>
<path d="M14 9h14v11H14zM17 4h3v6h-3zM22 4h3v6h-3zM14 18l4 2-6 13H8zM28 18l-4 2 6 13h4z" fill="#%s"/>%s%s</svg>"""
const BAR := '<rect x="6" y="35" width="%d" height="5" fill="#%s"/><rect x="6" y="35" width="%d" height="5" fill="#%s"/>'

## The sign stands between the rig and its number, and makes the badge wider.
const WARNING_WIDTH := 24.0
const WARNING := '<path d="M50 8L62 30H38z" fill="#%s" stroke="#%s" stroke-width="2" stroke-linejoin="round"/><path d="M50 15v7M50 24.5v2.5" stroke="#%s" stroke-width="2.5"/>'

## Whether slag may hurt it where it stands.
var in_zone := false:
	set(value):
		if in_zone != value:
			in_zone = value
			_write()

## The pictures so far, by width, whether it is chosen, how much health it shows and the colour of
## the warning sign, if it has one.
static var _rig_pictures: Dictionary[Array, ImageTexture] = {}

var _parts := PARTS


## `share` is from 0 to 1. A bar shows only while something is missing.
func show_health(share: float) -> void:
	var parts := clampi(ceili(share * PARTS), 0, PARTS) if share < 1.0 else PARTS
	if share < 1.0 and parts == PARTS:
		parts = PARTS - 1
	if parts != _parts:
		_parts = parts
		_write()


func _write() -> void:
	text = "\u2003 " + ("\u2002 " if in_zone else "") + str(_id)
	var width := roundi(font_size_on_map().x)
	var danger := Palette.shown(Palette.DANGER).to_html(false) if in_zone else ""
	var picture := [width, _chosen, _parts, danger]
	if picture not in _rig_pictures:
		var light := Palette.HULL_LIGHT.to_html(false)
		var room := width - 12
		var bar := "" if _parts == PARTS else BAR % [room, Palette.HULL_DARK.to_html(false), room * _parts / PARTS, light]
		var dark := Palette.ASH_DARK.to_html(false)
		var warning := WARNING % [danger, dark, dark] if in_zone else ""
		var image := Image.new()
		image.load_svg_from_string(RIG_DRAWING % [width, width - 4,
				(Palette.PAINT.darkened(0.3) if _chosen else Palette.ASH_DARK).to_html(false), light, 4 if _chosen else 2, light, bar, warning], SHARPNESS)
		image.generate_mipmaps()
		_rig_pictures[picture] = ImageTexture.create_from_image(image)
	_badge.texture = _rig_pictures[picture]
	modulate = Palette.HULL_LIGHT


func font_size_on_map() -> Vector2:
	return RIG_SIZE + Vector2(SIGN_WIDTH * (str(_id).length() - 1) + (WARNING_WIDTH if in_zone else 0.0), 0.0)
