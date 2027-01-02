class_name ShieldShape
extends Node3D
## A shield: a clear dome while it works, and only its outline while it does not.

const HEIGHT := 0.3
## How wide the post is at its foot, from its middle.
const POST := 1.6
## Loaded when first drawn, so that they take no memory while Looks.models is off.
const FOLDER := "res://art/defences/"
## How much of the dome shows while it has power, and at its dimmest while it has too little. It
## never goes out, because a shield without a dome is broken or not ready.
const CLEAR := 0.22
const DIMMEST := 0.07

## From 1 to 0 for every shield at once, while they lack power. PowerFeature changes it slowly.
static var brightness := 1.0

var ring := LandMarking.ring(3.0, 3.8, Palette.LAMP)

## In metres.
var radius := 0.0

var label := MapLabel.new("", 12.0)

## The post in the middle: a plain shape, or what holds the finished model, by Looks.models.
var stand: Node3D

var _dome: MeshInstance3D
var _edge: MeshInstance3D
## The plain shape of its upgrade. Stays empty with the finished model.
var _parts := UpgradeParts.new()
## The name of the finished model that is drawn. Empty for none.
var _drawn := ""
var _upgrade := ""
var _broken := false
## Its health, or why it does not work.
var _words := ""
var _is_whole := true
var _lacks_power := false
## The brightness that the dome is drawn with.
var _lit := 1.0


func _init(shield: Dictionary) -> void:
	_cover(shield.radius / Ground.UNITS_PER_METRE)
	stand = Node3D.new() if Looks.models else _plain_post()
	add_child(stand)
	add_child(_parts)
	ring.position.y = HEIGHT
	add_child(ring)
	# Each a line higher, so that two shields side by side can both be read.
	label.home.y = 70.0 * ((shield.id - 1) % 3)
	add_child(label)


## Shows an upgrade, or none if it is empty.
func fit(upgrade: String) -> void:
	_upgrade = upgrade
	if Looks.models:
		_draw_model()
	else:
		_parts.fit(upgrade)


## Which finished model is drawn. Empty for the usual one and for the plain shape.
func look() -> String:
	return _drawn


func _plain_post() -> MeshInstance3D:
	var post := CylinderMesh.new()
	post.top_radius = 0.8
	post.bottom_radius = POST
	post.height = 4.0
	var drawn := Shapes.shape(post, Palette.HULL, true)
	drawn.position.y = post.height / 2.0
	return drawn


## Every upgrade looks the same once it is broken.
func _draw_model() -> void:
	var wanted := "broken" if _broken else _upgrade
	if wanted == _drawn and stand.get_child_count() > 0:
		return
	_drawn = wanted
	for old in stand.get_children():
		stand.remove_child(old)
		old.queue_free()
	stand.add_child(UpgradeModels.model(FOLDER, "shield", wanted, "", UpgradeParts.PERSON, 0.0))


## Draws the dome and its edge. An upgrade can change how far they reach.
func _cover(new_radius: float) -> void:
	if _dome != null and new_radius == radius:
		return
	radius = new_radius
	for old: Node in [_dome, _edge]:
		if old != null:
			remove_child(old)
			old.queue_free()
	var half := SphereMesh.new()
	half.radius = radius
	half.height = radius
	half.is_hemisphere = true
	if Ground.land != null:
		# A whole ball, so that no gap shows where the land falls away.
		half.is_hemisphere = false
		half.height = radius * 2.0
	_lit = brightness
	_dome = Shapes.shape(half, Color(Palette.shown(Palette.SHIELD), lerpf(DIMMEST, CLEAR, _lit)))
	add_child(_dome)
	_edge = LandMarking.ring(radius - 0.4, radius, Palette.shown(Palette.SHIELD))
	_edge.position.y = HEIGHT
	add_child(_edge)


func _process(_delta: float) -> void:
	if _lit != brightness and not FrameSaver.saving:
		_lit = brightness
		var material: StandardMaterial3D = (_dome.mesh as PrimitiveMesh).material
		material.albedo_color.a = lerpf(DIMMEST, CLEAR, brightness)


## `lacks_power` is whether it takes more damage because there is too little power.
func update(shield: Dictionary, step: int, steps_per_second: int, lacks_power := false) -> void:
	position = Ground.to_world(shield.x, shield.y)
	_cover(shield.radius / Ground.UNITS_PER_METRE)
	var steps_to_ready: int = shield.ready_at_step - step
	_dome.visible = shield.health > 0 and steps_to_ready <= 0
	_broken = shield.health == 0
	if Looks.models:
		_draw_model()
	if shield.health == 0:
		label.text = tr("screen.map.broken")
	elif steps_to_ready > 0:
		label.text = tr("screen.map.ready_in").format(
				{"seconds": ceili(float(steps_to_ready) / steps_per_second)})
	else:
		label.text = "%d/%d" % [shield.health, shield.max_health]
	_words = label.text
	_lacks_power = lacks_power and shield.health > 0
	_is_whole = shield.health == shield.max_health and steps_to_ready <= 0 and not _lacks_power
	_say()


## Whether its words say nothing that the player must know.
func is_whole() -> bool:
	return _is_whole


## Lights its ring while the player has chosen it.
func choose(is_chosen: bool) -> void:
	ring.visible = is_chosen
	_say()


## Low power is only told where the player looks, because it is the same for every shield, and on a
## phone the words would hide each other. The panel and the list of the map say it all the time.
func _say() -> void:
	label.text = _words + ("\n" + tr("power.map.short") if _lacks_power and ring.visible else "")
