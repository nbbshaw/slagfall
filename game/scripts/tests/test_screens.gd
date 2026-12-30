extends "screen_test.gd"
## One screen opening another.


class FakeScreen:
	extends Node

	signal screen_wanted(id: StringName, details: Dictionary)

	var id: StringName
	var opened_with := []

	func open_with(details: Dictionary) -> void:
		opened_with.append([details, is_node_ready()])


class FakeMain:
	extends Main

	func _make_screen(id: StringName) -> Node:
		var made := FakeScreen.new()
		made.id = id
		return made


func test_details_reach_the_next_screen() -> void:
	var switcher := FakeMain.new()
	tree.root.add_child(switcher)
	var first: FakeScreen = switcher.screen
	_check(first.id == Main.FIRST and first.opened_with.is_empty(), "the first screen opens without details")
	first.screen_wanted.emit(&"region", {"region": 7})
	await tree.process_frame
	var second: FakeScreen = switcher.screen
	_check(second != first and second.id == &"region", "a screen opens another one")
	_check(second.opened_with == [[{"region": 7}, true]], "the new screen gets the details once, when it is ready")
	second.screen_wanted.emit(&"globe", {})
	await tree.process_frame
	_check((switcher.screen as FakeScreen).opened_with.is_empty(), "no details, no call")
	switcher.free()
