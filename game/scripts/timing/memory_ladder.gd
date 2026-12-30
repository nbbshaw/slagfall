extends Node
## Finds out what each kind of material costs in memory. For the timing build only, never for
## the game. Shows one more small thing at a time, says so in a line that starts with TIMING, and
## waits, so that Android's memory of the app can be read after each line. Nothing is taken away.
## Run it in a fresh start of the app, before any other stage: the graphics driver keeps what it
## has once made. Pass `-- quick` to try it on a computer.

const OWN_SUN := """
shader_type spatial;
render_mode unshaded;
void fragment() {
	vec3 sun = (VIEW_MATRIX * vec4(0.4, 0.8, 0.4, 0.0)).xyz;
	ALBEDO = vec3(0.6) * (0.3 + max(dot(NORMAL, sun), 0.0));
}
"""

var _wait_seconds := 1.0 if "quick" in OS.get_cmdline_user_args() else 10.0
var _shown := 0


func _ready() -> void:
	Engine.max_fps = 60
	await _say("empty")
	var camera := Camera3D.new()
	camera.position.z = 10.0
	add_child(camera)
	await _say("camera, nothing to see")
	await _show("plain, unlit", _standard({shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED}))
	await _show("the same again", _standard({shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED}))
	await _show("see-through, unlit", _standard({shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED,
			transparency = BaseMaterial3D.TRANSPARENCY_ALPHA}))
	var own_sun := ShaderMaterial.new()
	own_sun.shader = Shader.new()
	own_sun.shader.code = OWN_SUN
	await _show("sun worked out by the material itself", own_sun)
	await _show("lit for each corner", _standard({shading_mode = BaseMaterial3D.SHADING_MODE_PER_VERTEX}))
	await _show("lit", _standard({}))
	await _show("lit and glowing", _standard({emission_enabled = true}))
	for path: String in ["res://scenes/region/zone.gdshader", "res://scenes/region/ground.gdshader",
			"res://scenes/region/land/marking.gdshader", "res://scenes/region/land/path.gdshader",
			"res://art/terrain/land.gdshader"]:
		var material := ShaderMaterial.new()
		material.shader = load(path)
		await _show(path.get_file(), material)
	Looks.land = false
	Looks.models = false
	await _open("region screen, flat")
	Looks.land = true
	await _open("region screen, land")
	Looks.models = true
	await _open("region screen, land and models")
	print("TIMING ladder done")
	if "quick" in OS.get_cmdline_user_args():
		get_tree().quit()


func _standard(settings: Dictionary) -> StandardMaterial3D:
	var material := StandardMaterial3D.new()
	for setting: String in settings:
		material.set(setting, settings[setting])
	return material


func _show(what: String, material: Material) -> void:
	var cube := MeshInstance3D.new()
	cube.mesh = BoxMesh.new()
	cube.material_override = material
	cube.position = Vector3(_shown % 5 - 2, _shown / 5 - 1, 0) * 1.5
	_shown += 1
	add_child(cube)
	await _say(what)


func _open(what: String) -> void:
	var screen: Node = load("res://scenes/region/region_screen.tscn").instantiate()
	add_child(screen)
	await get_tree().process_frame
	screen.get_node("SimLink").start(1)
	await _say(what)
	screen.queue_free()
	await get_tree().process_frame


func _say(what: String) -> void:
	await get_tree().create_timer(1.0).timeout
	print("TIMING ladder, after %s: video %.1f MB, Godot's own %.1f MB%s. Waiting %.0f s" % [what,
		Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED) / 1e6,
		Performance.get_monitor(Performance.MEMORY_STATIC) / 1e6, _own_memory(), _wait_seconds])
	await get_tree().create_timer(_wait_seconds).timeout


## The app's own memory as Linux and Android count it, without graphics memory.
func _own_memory() -> String:
	var status := FileAccess.open("/proc/self/status", FileAccess.READ)
	while status != null and not status.eof_reached():
		var line := status.get_line()
		if line.begins_with("RssAnon"):
			return ", app %.1f MB" % (line.trim_prefix("RssAnon:").strip_edges().to_int() / 1000.0)
	return ""
