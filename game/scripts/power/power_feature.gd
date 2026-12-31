class_name PowerFeature
extends RegionFeature
## Power for shields: says when there is too little, and dims every shield while there is.
## The rules are in crates/sim/src/power.

## How long shields take to grow dim and bright again, in seconds of real time. At any speed of
## the game, and for all shields at once, so that it is never a flash. See docs/accessibility.md.
const PERIOD := 6.0
## The quickest that they go from bright to dim, in seconds, however fast power comes and goes.
const QUICKEST := 2.0
## After a frame that took long, they go on from where they were.
const LONGEST_FRAME := 0.1

var _panel := PowerPanel.new()
var _is_short := false
## How far into the period they are, in seconds.
var _time := 0.0


func is_on(snapshot: Dictionary) -> bool:
	return snapshot.has("power")


func clear() -> void:
	_panel.hide()
	_is_short = false
	_time = 0.0
	ShieldShape.brightness = 1.0


func top_panel() -> Control:
	return _panel


func show_snapshot(snapshot: Dictionary, _steps_per_second: int) -> void:
	_is_short = snapshot.power.is_short
	_panel.show_power(snapshot.power)


func show_event(event: Dictionary) -> void:
	match event.type:
		"power_short":
			notice_wanted.emit(tr("power.now_short").format({"times": PowerPanel.times(sim.snapshot().power)}))
		"power_back":
			notice_wanted.emit(tr("power.back"))


func words_at(kind: String, _at: Vector2i) -> String:
	return tr("power.short") + " " + _panel.effect(sim.snapshot().power) if kind == "pad" and _is_short else ""


func _process(delta: float) -> void:
	# Nothing moves in a long pause, which spares a phone's battery.
	if FrameSaver.saving:
		return
	_dim(minf(delta, LONGEST_FRAME))


func _dim(seconds: float) -> void:
	var wanted := 1.0
	if not _is_short:
		_time = 0.0
	elif Motion.reduced:
		wanted = 0.0
	else:
		_time = fmod(_time + seconds, PERIOD)
		wanted = (1.0 + cos(TAU * _time / PERIOD)) / 2.0
	ShieldShape.brightness = move_toward(ShieldShape.brightness, wanted, seconds / QUICKEST)
