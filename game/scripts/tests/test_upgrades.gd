extends "screen_test.gd"
## How upgrades show on the map.


## Measures the plain look, whatever the game uses.
func open_game() -> void:
	Looks.models = false
	Looks.land = false
	await super()


func test_upgrades_change_the_shapes() -> void:
	var sim := _new_paused_run()
	var crew: CrewShape = view._crews[1]
	var shield: ShieldShape = view._shields[1]
	_check(crew._parts[0].get_child_count() == 0 and shield._parts.get_child_count() == 0, "nothing is added while upgrades are off")
	var outlines := {}
	for upgrade: String in ["padded_suit", "runner_frame", "hot_cutter", "plated_suit"]:
		_fit(sim, "crew", upgrade)
		outlines[_outline(crew._parts[0])] = true
		_check(crew._parts[0].get_child_count() > 0, "%s has a shape" % upgrade)
	_check(outlines.size() == 4, "each upgrade gives a crew another outline")
	_check(crew._parts.size() == 3 and crew._parts.all(func(parts: UpgradeParts) -> bool: return parts.fitted == "plated_suit"), "everyone in the crew wears it")
	_check(crew._parts[0].scale.x * 5.4 < CrewShape.PERSON * 1.5, "it is as small as the people are")
	_check(view._crews[2]._parts[0].get_child_count() == 0, "another crew stays as it was")
	_check(shield._parts.get_child_count() == 0, "so does a shield with the same number")
	outlines.clear()
	for upgrade: String in ["tuned_dome", "wide_dome", "braced_dome"]:
		_fit(sim, "shield", upgrade)
		outlines[_outline(shield._parts)] = true
		_check(shield._parts.get_child_count() > 0, "%s has a shape" % upgrade)
	_check(outlines.size() == 3, "each upgrade gives a shield another outline")


func test_a_dome_grows_with_its_shield() -> void:
	var sim := _new_paused_run()
	var shield: ShieldShape = view._shields[1]
	var before := shield.radius
	var children := shield.get_child_count()
	sim.state.shields[0].radius *= 2
	_sim.advanced.emit(sim.steps)
	_check(is_equal_approx(shield.radius, before * 2.0), "the shield knows its new reach")
	_check(is_equal_approx((shield._dome.mesh as SphereMesh).radius, before * 2.0), "the dome is drawn as wide")
	_check(shield.get_child_count() == children, "the old dome is gone")


func _fit(sim: FakeSim, on: String, upgrade: String) -> void:
	sim.state.upgrades = {"parts": [], "fitted": [{"on": on, "id": 1, "upgrade": upgrade}]}
	_sim.advanced.emit(sim.steps)


func _outline(parts: Node3D) -> AABB:
	var whole := AABB()
	for part: MeshInstance3D in parts.get_children():
		whole = whole.merge(part.transform * part.get_aabb())
	return whole
