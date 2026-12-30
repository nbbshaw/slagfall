class_name GlobeScreen
extends Node3D
## The planet as a globe, and the zoom between it and the map of one region.
##
## One metre is one unit on both, so the zoom is only a camera move while the land under it
## unbends. It ends exactly where the region's map camera takes over.

## Another screen should open. The globe does not lead anywhere yet.
@warning_ignore("unused_signal")
signal screen_wanted(id: StringName)
## The player has arrived over a region's map. Holds the planet's `seed` and `size`, and the
## region's `index`, `face`, `x` and `y`.
signal region_opened(region: Dictionary)

enum Mode { GLOBE, ZOOMING, REGION }

const ZOOM_SECONDS := 1.8
## While the land is not ready, the camera waits here.
const WAIT_AT := 0.4
const APPEAR_SECONDS := 0.2
const BUTTON_ZOOM := 0.7
## The sun rides with the camera around the globe, so that the side in view is always lit.
const GLOBE_SUN := Vector3(-0.35, -0.84, 0.0)
const GLOBE_SUN_ENERGY := 2.2
const TARGET_SPEED := 5.0

@export var planet_seed := "1"
## Regions along each edge of a face, from 1 to 4.
@export_range(1, 4) var planet_size := 4

var mode := Mode.GLOBE

@onready var _link: PlanetLink = $PlanetLink
@onready var _view: GlobeView = $GlobeView
@onready var _globe_camera: GlobeCamera = $GlobeCamera
@onready var _region_camera: RegionCamera = $RegionCamera
@onready var _sun: DirectionalLight3D = $Sun
@onready var _hud: GlobeHud = $Hud
## How the sun shines on a region's own screen.
@onready var _region_sun := Quaternion(_sun.basis)
@onready var _region_sun_energy := _sun.light_energy

var _chosen := -1
## The region that is open or being opened, and where its middle is on the globe.
var _region := -1
var _frame := Transform3D.IDENTITY
## From 0 on the globe to 1 on the region's map.
var _zoom := 0.0
var _zoom_to := 0.0
var _appear := 0.0
## The height of the landing site. The map camera moves over the ground at this height.
var _ground_height := 0.0
## The point that the zoom ends over, on the region's map. It follows the real one smoothly,
## because that is only known once the land is made.
var _target := Vector3.ZERO


func _ready() -> void:
	var environment: Environment = $Environment.environment
	_view.sky = environment.background_color
	_link.globe_ready.connect(_on_globe_ready)
	_link.land_ready.connect(_on_land_ready)
	_link.globe_failed.connect(_hud.show_status.bind("globe.status.no_planet"))
	_link.land_failed.connect(_on_land_failed)
	_globe_camera.ground_tapped.connect(_on_globe_tapped)
	_globe_camera.entered.connect(_enter_nearest)
	_region_camera.left.connect(leave_region)
	_region_camera.bounds = Rect2(0.0, 0.0, GlobeView.REGION_METRES, GlobeView.REGION_METRES)
	_hud.region_pressed.connect(choose)
	_hud.enter_pressed.connect(func() -> void: open_region(_chosen))
	_hud.leave_pressed.connect(leave_region)
	_hud.closer_pressed.connect(_move_closer.bind(BUTTON_ZOOM))
	_hud.further_pressed.connect(_move_closer.bind(1.0 / BUTTON_ZOOM))
	open_planet(planet_seed, planet_size)


## Shows another planet. The seed is text, because it can be any 64-bit number.
func open_planet(new_seed: String, new_size: int) -> void:
	_chosen = -1
	_region = -1
	_zoom = 0.0
	_zoom_to = 0.0
	_view.clear()
	_set_mode(Mode.GLOBE)
	var started := _link.start(new_seed, new_size)
	_hud.show_planet(_link.facts)
	_hud.show_status("globe.status.planet" if started else "globe.status.no_planet")
	if not started:
		return
	_globe_camera.show_globe(_link.facts.radius, maxf(_link.facts.radius * 0.4, _region_camera.distance() * 1.1))
	_globe_camera.turn_to(_link.region_frame(_link.facts.landing_region).basis.y, true)


## Marks a region, says what it is and turns the globe to it. Choosing it again opens it.
func choose(region: int) -> void:
	if mode != Mode.GLOBE or region < 0:
		return
	if region == _chosen:
		open_region(region)
		return
	_chosen = region
	_view.choose(_link.facts.regions[region])
	_hud.show_region(region)
	_hud.show_place(true)
	_globe_camera.turn_to(_link.region_frame(region).basis.y, Motion.reduced)


## Flies down to a region's map.
func open_region(region: int) -> void:
	if mode != Mode.GLOBE or region < 0 or _link.facts.is_empty():
		return
	if region != _chosen:
		choose(region)
	_region = region
	_frame = _link.region_frame(region)
	_globe_camera.turn_to(_frame.basis.y, Motion.reduced)
	_target = Vector3(0.5, 0.0, 0.5) * GlobeView.REGION_METRES
	_region_camera.go_to(_target)
	_ground_height = 0.0
	_appear = 0.0
	_zoom_to = 1.0
	_view.focus(_frame)
	_set_mode(Mode.ZOOMING)
	_hud.show_status("globe.status.land")
	_link.start_land(region)


## Flies back up to the globe, also from halfway down.
func leave_region() -> void:
	if mode == Mode.GLOBE:
		return
	if mode == Mode.REGION:
		_target = _landing_point()
	_zoom_to = 0.0
	_hud.show_status("")
	_set_mode(Mode.ZOOMING)


func _process(delta: float) -> void:
	_globe_camera.turn(delta)
	match mode:
		Mode.GLOBE:
			_globe_camera.place()
			_view.shape(0.0, 0.0, _globe_camera.position)
			_sun.quaternion = _globe_camera.quaternion * Quaternion.from_euler(GLOBE_SUN)
			_sun.light_energy = GLOBE_SUN_ENERGY
		Mode.ZOOMING:
			_move_zoom(delta)


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"cancel") and mode != Mode.GLOBE:
		get_viewport().set_input_as_handled()
		leave_region()


func _move_zoom(delta: float) -> void:
	if _view.has_land():
		_appear = 1.0 if Motion.reduced else minf(_appear + delta / APPEAR_SECONDS, 1.0)
	# The camera sets off at once. It only waits, high up, if the land is not ready.
	var limit := 1.0 if _view.has_land() else WAIT_AT
	if Motion.reduced:
		_zoom = _zoom_to if _view.has_land() or _zoom_to == 0.0 else 0.0
	else:
		_zoom = move_toward(_zoom, minf(_zoom_to, maxf(limit, _zoom)), delta / ZOOM_SECONDS)
	if _zoom_to == 0.0:
		_appear = minf(_appear, smoothstep(0.0, 0.25, _zoom))
	_target = _target.lerp(_landing_point(), 1.0 - exp(-TARGET_SPEED * delta))
	if _zoom == 1.0 and _zoom_to == 1.0:
		_arrive()
	elif _zoom == 0.0 and _zoom_to == 0.0:
		_view.drop_land()
		_set_mode(Mode.GLOBE)
	else:
		_place_zoom()


## The point that the map camera looks at, measured from the region's corner.
func _landing_point() -> Vector3:
	return _region_camera.target() + Vector3.UP * _ground_height


## Places the camera, the land and the sun between the globe and the region's map.
func _place_zoom() -> void:
	var part := smoothstep(0.0, 1.0, _zoom)
	var start := _globe_camera.ground_frame().get_rotation_quaternion()
	var ground := Basis(start.slerp(_frame.basis.get_rotation_quaternion(), smoothstep(0.0, 0.6, _zoom)))
	var radius: float = _link.facts.radius
	# The last stretch closes any gap that is left to the real end.
	var over := _target.lerp(_landing_point(), part) + Vector3(-0.5, 0.0, -0.5) * GlobeView.REGION_METRES
	var pitch := lerpf(-PI / 2.0, MapCamera.PITCH, smoothstep(0.35, 1.0, _zoom))
	var distance := exp(lerpf(log(_globe_camera.altitude()), log(_region_camera.distance()), part))
	var facing := Basis(Vector3.RIGHT, pitch)
	_globe_camera.transform = Transform3D(ground, ground.y * radius) * Transform3D(facing, over * part + facing.z * distance)
	_view.shape(_zoom, _appear, _globe_camera.position)

	var globe_sun := _globe_camera.quaternion * Quaternion.from_euler(GLOBE_SUN)
	_sun.quaternion = globe_sun.slerp(_frame.basis.get_rotation_quaternion() * _region_sun, part)
	_sun.light_energy = lerpf(GLOBE_SUN_ENERGY, _region_sun_energy, part)


## Hands over to the map camera. The whole planet moves so that the region's corner is at the
## origin and its landing site at height 0, as on the region's own screen. Nothing moves in view.
func _arrive() -> void:
	_view.shape(1.0, 1.0, _globe_camera.position)
	_set_mode(Mode.REGION)
	_hud.show_status("")
	var region: Dictionary = _link.facts.regions[_region]
	region_opened.emit({
		"seed": _link.facts.seed, "size": _link.facts.size,
		"index": region.index, "face": region.face, "x": region.x, "y": region.y,
	})


func _set_mode(new_mode: Mode) -> void:
	mode = new_mode
	var on_map := mode == Mode.REGION
	_view.transform = Transform3D.IDENTITY
	if on_map:
		var corner := _frame.translated_local(Vector3(-0.5, 0.0, -0.5) * GlobeView.REGION_METRES + Vector3.UP * _ground_height)
		_view.transform = corner.affine_inverse()
		_sun.quaternion = _region_sun
		_sun.light_energy = _region_sun_energy
	_globe_camera.set_active(mode == Mode.GLOBE)
	_region_camera.set_active(on_map)
	(_region_camera if on_map else _globe_camera).make_current()
	if mode == Mode.ZOOMING:
		_place_zoom()
	_hud.show_place(mode == Mode.GLOBE)


func _move_closer(factor: float) -> void:
	var middle := get_viewport().get_visible_rect().size / 2.0
	match mode:
		Mode.GLOBE:
			_globe_camera.zoom_at(middle, factor)
		Mode.REGION:
			_region_camera.zoom_at(middle, factor)


func _enter_nearest() -> void:
	open_region(_link.region_towards(_globe_camera.ground_frame().y))


func _on_globe_tapped(point: Vector3) -> void:
	if point != Vector3.ZERO and not _link.facts.is_empty():
		choose(_link.region_towards(point))


func _on_globe_ready(globe: Dictionary) -> void:
	var facts := _link.facts
	await _view.wait_until_prepared()
	if not is_same(facts, _link.facts):
		return  # Another planet was opened in the meantime.
	_view.show_globe(globe, _link.facts, _link.region_frame(_link.facts.landing_region))
	if _chosen >= 0:
		_view.choose(_link.facts.regions[_chosen])
	if mode == Mode.GLOBE:
		_hud.show_status("")


func _on_land_ready(land: Dictionary) -> void:
	if mode != Mode.ZOOMING or land.index != _region:
		return
	_view.show_land(land)
	_ground_height = land.landing_site.y
	_region_camera.look_at_ground(land.landing_site)
	_hud.show_status("")


func _on_land_failed() -> void:
	leave_region()
	_hud.show_status("globe.status.no_land")
