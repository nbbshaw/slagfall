class_name AccessOptions
## What the player has turned on to make the game easier to use. Text size is in TextSize and
## less movement in Motion. `accessibility_section.gd` shows, saves and applies them all.

## Offers a list of everything that can be chosen on the map.
static var map_list := false
## Pauses when a warning starts, so that there is time to read and plan.
static var pause_at_warning := false
## Pauses when the report of a fall opens, so that nothing cools while the player reads.
static var pause_at_report := false


## A screen reader cannot use the map, so the list is always there for one.
static func wants_map_list() -> bool:
	return map_list or has_screen_reader()


static func has_screen_reader() -> bool:
	return DisplayServer.accessibility_screen_reader_active() == 1
