extends "screen_test.gd"
## The map drawn with fewer pixels on slow phones.

const FAST := 1.0 / 60.0
const SLOW := 1.0 / 30.0


func test_a_slow_phone_draws_fewer_pixels() -> void:
	var sharpness := _new_phone()
	_play(sharpness, FAST)
	_check(_drawn_at() == 1.0, "a fast phone keeps the sharp map")
	_play(sharpness, SLOW)
	_check(_drawn_at() == MapSharpness.LOWER, "a slow one draws fewer pixels")
	_play(sharpness, FAST)
	_play(sharpness, SLOW)
	_play(sharpness, SLOW)
	_check(_drawn_at() == MapSharpness.LOWER, "and keeps to that, because it helped")
	_put_back(sharpness)


func test_it_goes_back_once_if_that_does_not_help() -> void:
	var sharpness := _new_phone()
	_play(sharpness, SLOW)
	_play(sharpness, SLOW * 0.95)
	_check(_drawn_at() == 1.0, "the map is sharp again if the frames got no faster")
	_play(sharpness, SLOW)
	_play(sharpness, SLOW)
	_check(_drawn_at() == 1.0, "and it is never tried again")
	_put_back(sharpness)


func test_only_play_on_a_large_phone_counts() -> void:
	var sharpness := _new_phone()
	sharpness.is_phone = false
	_play(sharpness, SLOW)
	_check(_drawn_at() == 1.0, "a computer keeps the sharp map")
	sharpness.is_phone = true
	sharpness.short_side = func() -> int: return 720
	_play(sharpness, SLOW)
	_check(_drawn_at() == 1.0, "so does a small screen")
	sharpness.short_side = func() -> int: return 1080
	_sim.set_paused(true)
	_play(sharpness, SLOW)
	_check(_drawn_at() == 1.0, "a pause does not count")
	_sim.set_paused(false)
	FrameSaver.saving = true
	_play(sharpness, SLOW)
	FrameSaver.saving = false
	_check(_drawn_at() == 1.0, "nor do frames that are held back")
	_main.open_settings()
	_play(sharpness, SLOW)
	_check(_drawn_at() == 1.0, "nor do the settings")
	_main._close_settings()
	_sim.set_paused(false)
	for part in 4:
		_play(sharpness, SLOW, 4.0)
		_sim.set_paused(true)
		_play(sharpness, SLOW, 0.1)
		_sim.set_paused(false)
	_check(_drawn_at() == 1.0, "short bits of play are not added up")
	_put_back(sharpness)


func test_the_play_log_tells() -> void:
	var sharpness := _new_phone()
	_play(sharpness, SLOW)
	var line: String = screen.get_node("PlayLog").text().strip_edges().split("\n")[-1]
	var told: Dictionary = JSON.parse_string(line)
	_check(told.type == "map_sharpness" and told.sharpness == MapSharpness.LOWER, "the log shows the change, not " + line)
	_put_back(sharpness)


## The game's own watcher, as if on a phone, during a run.
func _new_phone() -> MapSharpness:
	_new_paused_run()
	_sim.set_paused(false)
	_sim.set_process(false)
	var sharpness: MapSharpness = _main.map_sharpness
	sharpness.set_process(false)
	sharpness._state = MapSharpness.WATCHING
	sharpness._begin()
	sharpness.is_phone = true
	sharpness.short_side = func() -> int: return 1080
	return sharpness


func _play(sharpness: MapSharpness, frame: float, seconds := 7.5) -> void:
	for at in ceili(seconds / frame):
		sharpness._process(frame)


func _drawn_at() -> float:
	return tree.root.scaling_3d_scale


func _put_back(sharpness: MapSharpness) -> void:
	tree.root.scaling_3d_scale = 1.0
	sharpness.is_phone = false
	sharpness.set_process(true)
	_sim.set_paused(true)
	_sim.set_process(true)
