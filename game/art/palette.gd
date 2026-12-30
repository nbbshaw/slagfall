class_name Palette
## The shared colours of Slagfall. This file is their only definition.
## art-source/README.md says what each one is for.

# Ground and rock: cold and quiet, so that everything else stands out.
const ASH_DARK := Color("#1f252b")
const ASH := Color("#3a434c")
const ASH_LIGHT := Color("#535d66")
const DUST := Color("#433e38")

# Buildings, vehicles and crews.
const HULL_DARK := Color("#4d4a4b")
const HULL := Color("#8b8782")
const HULL_LIGHT := Color("#d9d3c7")
const RUST := Color("#8a4b32")
const LAMP := Color("#ffdf9e")

# Meaning. Use these only for what they are named after.
const SLAG_CORE := Color("#fff6d6")
const SLAG := Color("#ff8a1f")
const SLAG_DULL := Color("#c8321e")
const DANGER := Color("#ff5c93")
const SHIELD := Color("#4cc9f0")
const MACHINE := Color("#b08cff")
const FOG := Color("#a8a77c")
const FROST := Color("#a9bcc6")
const GRIT := Color("#c09a6c")
const WIND := Color("#98a0a6")
const SPORES := Color("#9a9c4e")
const FLARE := Color("#d0a85c")

# Growing things in farms. Never on wild ground.
const PLANT := Color("#5f8a55")

## Stand-ins for players who are colour-blind, used while `colour_blind_friendly` is on.
## Shapes, words and puffs still carry every meaning.
const FRIENDLY: Dictionary[Color, Color] = {
	SLAG_DULL: Color("#e03c1e"),
	DANGER: Color("#d375ff"),
	SHIELD: Color("#70f0ff"),
}

## Set this from the player's settings. Anything already drawn needs drawing again.
static var colour_blind_friendly := false


## The colour to draw for a colour with a meaning, such as `shown(Palette.DANGER)`.
static func shown(colour: Color) -> Color:
	return FRIENDLY.get(colour, colour) if colour_blind_friendly else colour


## The colour of slag at each step of heat, from 0 for cold to 3 for just landed.
static func slag(heat: int) -> Color:
	var cold := HULL if colour_blind_friendly else RUST
	return shown([cold, SLAG_DULL, SLAG, SLAG_CORE][clampi(heat, 0, 3)])
