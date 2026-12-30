class_name AccessOptions
## What the player has turned on to make the game easier to use. Text size is in TextSize and
## less movement in Motion. No setting changes these yet.

## Offers a list of everything that can be chosen on the map.
static var map_list := false


## A screen reader cannot use the map, so the list is always there for one.
static func wants_map_list() -> bool:
	return map_list or has_screen_reader()


static func has_screen_reader() -> bool:
	return DisplayServer.accessibility_screen_reader_active() == 1
