class_name Lessons
## Which lessons this player has learned. They belong to the player and not to a run, so they
## are kept with the settings on this device. A missing file only shows the hints again.

const GATHER := "gather"
const SHELTER := "shelter"
const HOT_SLAG := "hot_slag"
const REPAIR := "repair"
const MOVE_SHIELD := "move_shield"
const BEACON := "beacon"
const BUILD_GUN := "build_gun"
const MEET_MACHINES := "meet_machines"
const SEND_RIGS := "send_rigs"
const MARCH := "march"
const DRILL := "drill"
const BELTS := "belts"
const POWDER := "powder"
const CHARGE := "charge"
const LEVEL := "level"
const NEW_SHIELD := "new_shield"
const TREAT := "treat"
const SPEED := "speed"
const ALL: Array[String] = [GATHER, SHELTER, HOT_SLAG, REPAIR, MOVE_SHIELD, BEACON,
		BUILD_GUN, MEET_MACHINES, SEND_RIGS, MARCH, DRILL, BELTS, POWDER, CHARGE, LEVEL, NEW_SHIELD, TREAT, SPEED]

## Warnings rather than lessons in how to do something. To have read one is enough.
const TO_READ: Array[String] = [BUILD_GUN, MEET_MACHINES, MARCH, DRILL, POWDER]

## Worth saying again in later calms and later runs, until the player has done it.
const TO_REPEAT: Array[String] = [LEVEL]

const SECTION := "lessons"


static func knows(lesson: String) -> bool:
	return Settings.read(SECTION, lesson, false)


static func learn(lesson: String) -> void:
	if not knows(lesson):
		Settings.write(SECTION, lesson, true)


static func forget_all() -> void:
	Settings.clear(SECTION)
