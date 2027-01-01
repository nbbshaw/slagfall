extends "screen_test.gd"
## What tells a player whether a shield that they place covers the outpost.


class MovingSim:
	extends FakeSim

	func send(sent: Dictionary) -> Array:
		if sent.type == "move_shield" and refusal.is_empty():
			command = sent
			# A new list, because the real simulation never changes a snapshot it has given.
			state.shields = state.shields.map(func(shield: Dictionary) -> Dictionary:
				return shield.merged({"x": sent.x, "y": sent.y}, true) if shield.id == sent.shield else shield)
			return [{"type": "shield_placed", "step": steps, "shield": sent.shield, "x": sent.x, "y": sent.y,
					"ready_at_step": steps + 150}]
		return super(sent)


## Measures the plain look, whatever the game uses.
func open_game() -> void:
	Looks.models = false
	Looks.land = false
	await super()


func test_ring_while_placing() -> void:
	_run(8192)
	_check(view._reach == null, "no ring before a shield is chosen")
	await tree.process_frame
	await tree.process_frame
	await _tap(_centre("BuildShield"))
	_check(view._reach != null and view._reach.position.distance_to(Ground.to_world(8192, 8192)) < 0.1, "a new shield shows it, around the outpost")
	orders.clear()
	_check(view._reach == null, "it goes when nothing is placed")
	await _tap(_on_screen(8192, 6000))
	_check(orders.chosen_shield() == 1 and view._reach != null, "so does a shield that can be moved")
	_sim.start(1)
	await tree.process_frame
	_check(view._reach == null, "a new run starts without it")


func test_words_when_the_outpost_is_left_open() -> void:
	var sim := _run(7600)
	_move(8300)
	_check(not _warned(), "a move inside the ring says nothing")
	_move(4000)
	_check(_warned(), "moving the last shield away is said: " + hud.notice._text.text)
	_move(5000)
	_check(not _warned(), "but only once")
	_move(8300)
	sim.refusal = "not_calm"
	_move(4000)
	_check(not _warned(), "a refused move says why it was refused")


func test_another_shield_still_covers_it() -> void:
	var sim := _run(7600)
	sim.state.shields = sim.state.shields + [sim._shield(2, 8192, 8000)]
	_sim.advanced.emit(sim.steps)
	_move(4000)
	_check(not _warned(), "nothing is said while another shield covers it")


## A run with a shield at this `y`, straight behind the outpost.
func _run(y: int) -> FakeSim:
	_sim.make_sim = func() -> Object: return MovingSim.new()
	_sim.start(1)
	_sim.set_paused(false)
	_sim.set_paused(true)
	var sim: FakeSim = _sim._sim
	sim.state.shields = [sim._shield(1, 8192, 6000 if y == 8192 else y)]
	_sim.advanced.emit(sim.steps)
	return sim


func _move(y: int) -> void:
	hud.notice.hide()
	orders.command_given.emit({"type": "move_shield", "shield": 1, "x": 8192, "y": y})


func _warned() -> bool:
	return hud.notice.is_visible_in_tree() and TranslationServer.translate("screen.shield.leaves_outpost") in hud.notice._text.text
