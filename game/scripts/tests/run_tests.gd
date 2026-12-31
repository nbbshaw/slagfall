extends SceneTree
## Drives the game with real input events against a stand-in simulation. Runs every file
## here named test_*.gd, so a new area only needs a new file.
## Run: godot --headless --path game --script res://scripts/tests/run_tests.gd
## Add the name of an area, such as `-- report`, to run only that one.

const FOLDER := "res://scripts/tests"

var _failed := 0
var _errors := ErrorCounter.new()


## Counts script errors anywhere in the game while the tests run.
class ErrorCounter:
	extends Logger
	var count := 0
	func _log_error(_function: String, _file: String, _line: int, _code: String, _rationale: String,
			_editor_notify: bool, error_type: int, _backtraces: Array[ScriptBacktrace]) -> void:
		if error_type == ERROR_TYPE_SCRIPT:
			count += 1


func _initialize() -> void:
	OS.add_logger(_errors)
	# The window only accepts a size once it is running.
	await process_frame
	var only := OS.get_cmdline_user_args()
	var count := 0
	var areas: Array[String] = []
	for file in DirAccess.get_files_at(FOLDER):
		var area := file.trim_prefix("test_").trim_suffix(".gd")
		if file.begins_with("test_") and file.ends_with(".gd") and (only.is_empty() or area in only):
			areas.append(area)
			count += await _run(area, FOLDER.path_join(file))
	for area in only:
		if area not in areas:
			_fail("there is no test_%s.gd" % area)
	if areas.is_empty():
		_fail("there were no tests to run")
	# Also catches errors between tests, such as while the game opens.
	if _errors.count > 0:
		_fail("there were %d script errors" % _errors.count)
	print("Tests: %d. Failed checks: %d" % [count, _failed])
	quit(1 if _failed else 0)


func _fail(what: String) -> void:
	_failed += 1
	printerr("FAILED: " + what)


## Runs one file and returns how many tests it has.
func _run(area: String, path: String) -> int:
	var script: GDScript = load(path)
	if script == null or not script.can_instantiate():
		_fail("cannot load " + path)
		return 0
	var orphans := Node.get_orphan_node_ids()
	var models := Looks.models
	var land := Looks.land
	var tests: Object = script.new()
	tests.tree = self
	await tests.open_game()
	var count := 0
	for method in script.get_script_method_list():
		if not method.name.begins_with("test_"):
			continue
		count += 1
		var errors := _errors.count
		await tests.call(method.name)
		# A script error stops a test early without any other sign.
		if _errors.count > errors:
			_fail("%s in %s had a script error" % [method.name, area])
	await tests.close_game()
	# A file may choose the look that it measures. The next one gets the game's own.
	Looks.models = models
	Looks.land = land
	_failed += tests.failed
	_look_for_orphans(area, orphans)
	if count == 0:
		_fail("there are no tests in " + path)
	return count


## Parts of the game that are never freed crash an exported game as it closes.
func _look_for_orphans(area: String, before: Array[int]) -> void:
	for id in Node.get_orphan_node_ids():
		if id not in before:
			var node := instance_from_id(id) as Node
			var script: Script = node.get_script()
			_fail("%s leaves a part behind: %s, %s" % [area, node, script.resource_path if script != null else node.get_class()])
