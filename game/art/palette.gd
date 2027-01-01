class_name Palette
## The shared colours of Slagfall. This file is their only definition.
## art-source/README.md says what each one is for. Finished models find a colour by its place in this
## list, so add new ones at the end and never move one.

# Ground and rock: cold and quiet, so that everything else stands out.
const ASH_DARK := Color("#241f22")
const ASH := Color("#3d383a")
const ASH_LIGHT := Color("#625857")
const DUST := Color("#4c332a")

# Buildings, vehicles and crews.
const HULL_DARK := Color("#42464a")
const HULL := Color("#868a88")
const HULL_LIGHT := Color("#e2ddd2")
const PAINT := Color("#3b9584")
const LAMP := Color("#ffdf9e")

# Meaning. Use these only for what they are named after.
const SLAG_CORE := Color("#fff6d6")
const SLAG := Color("#ff8a1f")
const SLAG_DULL := Color("#c8321e")
const DANGER := Color("#ff5c93")
const SHIELD := Color("#4cc9f0")
const MACHINE := Color("#b08cff")
const FOG := Color("#a8a77c")

# Growing things in farms. Never on wild ground.
const PLANT := Color("#5f8a55")

# Metal that has gone cold, and old rust that is nobody's paint: hostile machines, wrecks and copper.
const SLAG_COLD := Color("#8a4b32")
const OLD_RUST := Color("#8a4b32")

# The other kinds of weather. Acid fog has FOG.
const FROST := Color("#a9bcc6")
const GRIT := Color("#c09a6c")
const WIND := Color("#98a0a6")
# No weather has this any more, only the stones of a deposit. It stays in its place, because models
# find a colour by its place among these.
const SPORES := Color("#9a9c4e")
const FLARE := Color("#d0a85c")

## Stand-ins for players who are colour-blind, used while `colour_blind_friendly` is on.
## Shapes, words and puffs still carry every meaning.
const FRIENDLY: Dictionary[Color, Color] = {
	SLAG_DULL: Color("#e03c1e"),
	DANGER: Color("#d375ff"),
	SHIELD: Color("#70f0ff"),
	MACHINE: Color("#ddff00"),
}

## Set this from the player's settings. Anything already drawn needs drawing again.
static var colour_blind_friendly := false


## The colour to draw for a colour with a meaning, such as `shown(Palette.DANGER)`.
static func shown(colour: Color) -> Color:
	return FRIENDLY.get(colour, colour) if colour_blind_friendly else colour


## The colour of slag at each step of heat, from 0 for cold to 3 for just landed.
static func slag(heat: int) -> Color:
	# Not in FRIENDLY, because OLD_RUST has the same value as SLAG_COLD and does not change.
	var cold := Color("#aa99bb") if colour_blind_friendly else SLAG_COLD
	return shown([cold, SLAG_DULL, SLAG, SLAG_CORE][clampi(heat, 0, 3)])
