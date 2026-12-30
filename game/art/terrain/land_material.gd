class_name LandMaterial
extends ShaderMaterial
## Draws a region's ground, for a mesh with its origin at the region's corner and
## 1 unit to 1 metre.

## For the timing build only: where the shader and the patterns come from.
static var folder := "res://art/timing_old/"
static var shader_file := "land.gdshader"
## The dark and light colour of each kind of ground, in the order of the ground numbers
## in crates/planet/src/region.rs. patterns.png holds their patterns in the same order.
## Numbers without a colour here are drawn as dust.
const COLOURS: Dictionary[String, Array] = {
	"Dust": [Palette.DUST * 0.55, Palette.DUST * 1.15],
	"Rock": [Palette.ASH_DARK * 0.8, Palette.ASH * 1.2],
	"OldSlag": [Palette.ASH_DARK * 0.7, Palette.ASH * 1.15],
	"Glass": [Palette.ASH_DARK * 0.8, Palette.ASH_LIGHT],
	"MoltenSlag": [Palette.ASH_DARK, Palette.SLAG_DULL * 0.6],
	"Fungus": [Palette.ASH_DARK * 0.75, Palette.HULL_DARK],
	"Ice": [Palette.ASH * 0.7, Palette.ASH_LIGHT * 1.3],
	"Ruin": [Palette.ASH_DARK * 0.8, Palette.HULL_DARK * 1.05],
}

## Molten slag is drawn as if it had at least this fall risk, a little above sheltered. Far above
## would pull the line around neighbouring shelter in towards the middle of its tiles.
const MOLTEN_RISK := 60

## How clearly the tile grid shows, from 0 for not at all to 1.
var grid_strength := 1.0:
	set(value):
		grid_strength = value
		set_shader_parameter("grid_strength", value)


func _init(ground: PackedByteArray, tiles_per_side: int, fall_risk := PackedByteArray()) -> void:
	shader = load(folder + shader_file)
	set_shader_parameter("patterns", load(folder + "patterns.png"))
	set_shader_parameter("dark_colours", _colours(0))
	set_shader_parameter("light_colours", _colours(1))
	set_shader_parameter("grid_colour", Palette.ASH_LIGHT)
	set_shader_parameter("shelter_edge_colour", Palette.ASH_LIGHT)
	show_ground(ground, tiles_per_side, fall_risk)


## Shows other land. Takes the generator's ground numbers, one byte for each tile, row by row.
## With the generator's fall risk in the same form, sheltered ground is marked too, except
## molten slag, because no crew can stand there.
func show_ground(ground: PackedByteArray, tiles_per_side: int, fall_risk := PackedByteArray()) -> void:
	set_shader_parameter("ground_map", _map(ground, tiles_per_side))
	fall_risk = fall_risk.duplicate()
	var molten := COLOURS.keys().find("MoltenSlag")
	for tile in fall_risk.size():
		if ground[tile] == molten:
			fall_risk[tile] = maxi(fall_risk[tile], MOLTEN_RISK)
	set_shader_parameter("fall_risk_map", null if fall_risk.is_empty() else _map(fall_risk, tiles_per_side))


func _map(tiles: PackedByteArray, tiles_per_side: int) -> ImageTexture:
	return ImageTexture.create_from_image(
			Image.create_from_data(tiles_per_side, tiles_per_side, false, Image.FORMAT_R8, tiles))


func _colours(place: int) -> PackedColorArray:
	return PackedColorArray(COLOURS.values().map(func(pair: Array) -> Color: return pair[place]))
