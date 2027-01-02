extends "screen_test.gd"
## A feature gets its taps, buttons, words and list entries without the screen knowing it.


class Posts:
	extends RegionFeature
	var button := new_button("AddPost", "Add post")
	var label := MapLabel.new("Post", 0.0)
	var picked := []
	var placed := []
	var seen := []
	var cleared := 0
	var choice := []
	var top := PanelContainer.new()
	var bar := PanelContainer.new()

	func _init() -> void:
		add_child(label)
		for panel: Control in [top, bar]:
			panel.custom_minimum_size = Vector2(120, 60)
			panel.hide()
		button.pressed.connect(func() -> void: orders.place_with(self, "Tap where the post goes"))

	func is_on(snapshot: Dictionary) -> bool:
		return snapshot.has("posts")

	func clear() -> void:
		cleared += 1
		button.hide()

	func show_snapshot(_snapshot: Dictionary, _steps_per_second: int) -> void:
		button.show()
		top.show()

	func show_choice(crew: int, thing: int, placing: bool) -> void:
		choice = [crew, thing, placing]
		bar.visible = thing != 0

	func top_panel() -> Control:
		return top

	func order_panel() -> Control:
		return bar

	func words_at(kind: String, _at: Vector2i) -> String:
		return "Here is a %s." % kind

	func show_event(event: Dictionary) -> void:
		seen.append(event.type)

	func things(snapshot: Dictionary) -> Array[Dictionary]:
		var found: Array[Dictionary] = []
		for post: Dictionary in snapshot.posts:
			found.append({"kind": "post", "id": post.id, "x": post.x, "y": post.y, "width": 2.0, "height": 2.0,
					"text": "Post %d stands." % post.id})
		return found

	func pick(target: Dictionary, crew: int) -> bool:
		picked.append([target.id, crew])
		if crew != 0:
			order_given.emit({"type": "mend_post", "crew": crew, "post": target.id})
		else:
			orders.choose_thing(self, target.id, "Post chosen")
		return true

	func place(at: Vector2i, thing: Dictionary) -> void:
		placed.append([at, thing.get("id", 0)])
		if thing.is_empty():
			orders.clear()
			order_given.emit({"type": "place_post", "x": at.x, "y": at.y})

	func buttons() -> Array[Button]:
		return [button]

	func labels() -> Array[MapLabel]:
		return [label]

	func report(whole_run: bool) -> String:
		return "" if whole_run else "Posts lost: 1"


func test_a_feature_has_its_place() -> void:
	var posts := Posts.new()
	screen.add_feature(posts)
	var sim := _new_paused_run()
	await tree.process_frame
	_check(posts.cleared == 1, "a new run clears it")
	_check(not posts.button.is_visible_in_tree(), "its button is hidden in a run without it")
	_check(not hud.targets.feature_things.call().size(), "and it has nothing to choose")
	sim.state["posts"] = [{"id": 7, "x": 11000, "y": 7000}]
	_sim.advanced.emit(sim.steps)
	await tree.process_frame
	orders.toggle_crew(1)
	await _show_crew_orders()
	_check(posts.button.is_visible_in_tree(), "its button shows among the orders for a crew once the run has it")
	_check(posts.button.global_position.x > _control("Treat").global_position.x, "after those that are always there")
	orders.toggle_crew(1)
	sim.command = {}
	_check(posts.label in view.feature_labels.call(), "its words make room for others")

	await _tap(_on_screen(11000, 7000))
	_check(posts.picked == [[7, 0]], "a tap chooses its thing: %s" % [posts.picked])
	_check(posts.choice == [0, 7, false] and _control("Cancel").is_visible_in_tree(), "which stays chosen")
	await tree.process_frame
	await tree.process_frame
	for panel: Control in [posts.top, posts.bar]:
		_check(panel.is_visible_in_tree() and panel.get_global_rect() in hud.covers(), "words keep clear of its panels")
		_check(hud.covered_parts().any(func(part: Rect2) -> bool: return part.encloses(panel.get_global_rect())),
				"and so do the keys")
	await _tap(_on_screen(12500, 9000))
	_check(posts.choice == [0, 0, false] and sim.command.is_empty(), "a tap beside it lets it go")
	await _tap(_on_screen(11000, 7000))
	await _tap(_centre("Crew2"))
	_check(posts.choice == [2, 0, false], "choosing a crew lets it go")
	await _tap(_on_screen(11000, 7000))
	_check(posts.picked[-1] == [7, 2] and sim.command.type == "mend_post", "a chosen crew can work on it")
	orders.toggle_crew(2)
	await _tap(_on_screen(12500, 9000))
	_check(sim.command.type == "move_crew", "the ground beside it is still ground")
	orders.clear()


func test_a_feature_gets_places() -> void:
	var posts: Posts = screen.get_node("Features").get_child(-1)
	var sim: FakeSim = _sim._sim
	orders.toggle_crew(1)
	await _tap_crew_order("AddPost")
	_check(orders.placing == posts and "post goes" in _text("Notice"), "it can ask for a place")
	_check(_control("Cancel").is_visible_in_tree(), "which can be cancelled")
	await _tap(_on_screen(11000, 7000))
	_check(posts.placed[-1][1] == 7, "it hears what is at the place")
	_check(orders.placing == posts, "it goes on until it says so")
	await _tap(_on_screen(12000, 11000))
	_check(sim.command.type == "place_post" and absi(sim.command.x - 12000) < 30, "it gives the order")
	_check(orders.placing == null and (_control("Cancel") as Button).disabled, "and ends the choice")
	orders.toggle_crew(1)
	await _tap_crew_order("AddPost")
	await _tap(_centre("Cancel"))
	_check(orders.placing == null and not _control("NoticePanel").visible, "Cancel ends it, and takes its hint away")
	orders.toggle_crew(1)
	await _tap_crew_order("AddPost")
	await _press_key(KEY_ESCAPE)
	_check(orders.placing == null, "Escape ends it too")


func test_a_feature_is_in_the_list_and_the_report() -> void:
	hud.targets.open()
	var rows := _control("Things").get_children()
	var row: Array = rows.filter(func(button: Button) -> bool: return button.text.begins_with("Post 7 stands."))
	_check(row.size() == 1 and "north" in row[0].text, "the list says what and where it is")
	var posts: Posts = screen.get_node("Features").get_child(-1)
	posts.picked.clear()
	row[0].pressed.emit()
	_check(posts.picked == [[7, 0]], "and chooses it")
	_check("Here is a pad." in rows[0].text and "Here is a place." in _text("Place"), "it adds to the pad and open ground")
	_check(_sim.ask(&"steps_per_second") == 20, "it can ask the simulation")
	var sim: FakeSim = _sim._sim
	sim.state.posts = []
	_sim.advanced.emit(sim.steps)
	_check(posts.choice[1] == 0, "a thing that is gone is no longer chosen")
	hud.targets.close()
	_sim.event_received.emit({"type": "phase_started", "phase": "salvage", "fall": 1, "step": 1, "ends_at_step": 900})
	_check("Posts lost: 1" in hud.report.find_children("*", "Label", true, false).map(
			func(label: Label) -> String: return label.text).reduce(func(a: String, b: String) -> String: return a + b),
			"the report has its words")
	_check(posts.seen[-1] == "phase_started", "it hears events")
