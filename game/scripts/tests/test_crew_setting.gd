extends "screen_test.gd"
## Whether crews take shelter by themselves: a setting that each run is told about.


func test_shelter_alone() -> void:
	var told := []
	_sim.command_given.connect(func(command: Dictionary) -> void: told.append(command.get("on")))
	_new_paused_run()
	_check(told.is_empty(), "a run starts with it on, so there is nothing to tell")
	_change(false)
	_check(told == [false], "a change reaches the run at once, not %s" % [told])
	_change(false)
	_check(told == [false], "and only once")
	_sim.save()

	told.clear()
	_sim.start(2)
	_check(told == [false] and _sim.waits_for_order and _sim.paused, "a new run is told, and its clock still waits")
	_check(_sim.continue_run().is_empty() and told == [false, false], "so is a saved run, which may have either")
	_change(true)
	_check(told == [false, false, true], "it can be switched on again")

	_sim.event_received.emit({"type": "run_ended", "step": 1, "outcome": "survived", "fall": 1, "rare_metal": 1,
			"rare_metal_gathered": 2})
	_change(false)
	_check(told.size() == 3, "a run that is over is told nothing")


## The others use a stand-in, which cannot tell whether the simulation knows the command.
func test_the_simulation_knows_it() -> void:
	var answers := []
	_sim.make_sim = func() -> Object: return ClassDB.instantiate(SimLink.SIM_CLASS)
	_sim.event_received.connect(func(event: Dictionary) -> void: answers.append(event))
	_change(true)
	_check(_sim.start(3).is_empty(), "a real run starts")
	answers.clear()
	_change(false)
	_change(true)
	_check(answers.map(func(event: Dictionary) -> Array: return [event.type, event.get("on")]) == [
			["shelter_alone_set", false], ["shelter_alone_set", true]], "the simulation takes both choices, not %s" % [answers])


## Opens the settings, sets the switch and closes them again.
func _change(on: bool) -> void:
	_main.open_settings()
	(_main.settings.find_child("ShelterAlone", true, false) as CheckButton).button_pressed = on
	_main._close_settings()
