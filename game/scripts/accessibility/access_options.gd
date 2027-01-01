class_name AccessOptions
## What the player has turned on to make the game easier to use. Text size is in TextSize and
## less movement in Motion. `accessibility_section.gd` shows, saves and applies them all.

## Offers a list of everything that can be chosen on the map.
static var map_list := false
## Goes back to 1x when a warning starts, because its first seconds count the most. On at first.
static var slow_at_warning := true
## Pauses when a warning starts, so that there is time to read and plan.
static var pause_at_warning := false
## Pauses when a landing zone that was only rough becomes exact and a crew has to leave it.
static var pause_to_leave := false
## Pauses when the report of a fall opens, so that nothing cools while the player reads.
static var pause_at_report := false


static func has_screen_reader() -> bool:
	return DisplayServer.accessibility_screen_reader_active() == 1
