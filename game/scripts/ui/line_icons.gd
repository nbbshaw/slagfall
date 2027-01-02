class_name LineIcons
## The small white pictures beside the words of the order buttons. A button's name decides which
## one it gets, so that a feature need not know of them.

## In larger text the words need the room, and beside the words also on a narrower screen. Another
## row of buttons would cover more of the map.
const LARGE_TEXT := 1.2
const NARROW := 960.0

const ICONS := {
	&"AddCrews": preload("res://art/line_icons/crews.svg"),
	&"AllCrews": preload("res://art/line_icons/crews.svg"),
	&"Beacon": preload("res://art/line_icons/beacon.svg"),
	&"Belt": preload("res://art/line_icons/belt.svg"),
	&"Build": preload("res://art/line_icons/build.svg"),
	&"BuildMemorial": preload("res://art/line_icons/memorial.svg"),
	&"BuildShield": preload("res://art/line_icons/new_shield.svg"),
	&"CallProvingFall": preload("res://art/line_icons/last_stand.svg"),
	&"Cancel": preload("res://art/line_icons/cancel.svg"),
	&"CloseBuild": preload("res://art/line_icons/cancel.svg"),
	&"CloseRigs": preload("res://art/line_icons/cancel.svg"),
	&"FetchCrew": preload("res://art/line_icons/fetch.svg"),
	&"Gather": preload("res://art/line_icons/metal.svg"),
	&"GetCharge": preload("res://art/line_icons/charge.svg"),
	&"GuardRig": preload("res://art/line_icons/rig.svg"),
	&"Hiring": preload("res://art/line_icons/hire.svg"),
	&"Kind_power_generator": preload("res://art/line_icons/generator.svg"),
	&"Kind_ground_gun": preload("res://art/line_icons/ground_gun.svg"),
	&"Kind_powder_workshop": preload("res://art/line_icons/workshop.svg"),
	&"Kind_sulphur_drill": preload("res://art/line_icons/drill.svg"),
	&"Memorial": preload("res://art/line_icons/memorial.svg"),
	&"NewTruck": preload("res://art/line_icons/truck.svg"),
	&"RepairPad": preload("res://art/line_icons/repair_outpost.svg"),
	&"RepairShield": preload("res://art/line_icons/repair_shield.svg"),
	&"RepairTruck": preload("res://art/line_icons/repair_outpost.svg"),
	&"RideTruck": preload("res://art/line_icons/truck.svg"),
	&"Road": preload("res://art/line_icons/road.svg"),
	&"Shelter": preload("res://art/line_icons/shelter.svg"),
	&"Treat": preload("res://art/line_icons/treat.svg"),
	&"Upgrade": preload("res://art/line_icons/upgrade.svg"),
	&"Walls": preload("res://art/line_icons/walls.svg"),
}


## Gives a button its icon, or takes it away where there is no room. `above` puts it over the word
## instead of beside it.
static func fit(button: Button, above := false) -> void:
	var has_room := TextSize.factor < LARGE_TEXT and (above or SafeArea.room(button).x >= NARROW)
	# Above two lines there is no room, even where there is room beside them.
	if above and "\n" in button.tr(button.text):
		has_room = false
	button.icon = ICONS.get(button.name) if has_room else null
	# For an icon above the words, Godot keeps room for the words twice and adds the icon to that.
	# An icon that expands into the free room is not added, so the button is no higher than one
	# with two lines of words.
	button.expand_icon = above
	if above:
		# A button keeps room above its words for an icon even when it has none.
		button.vertical_icon_alignment = VERTICAL_ALIGNMENT_TOP if button.icon != null else VERTICAL_ALIGNMENT_CENTER
