class_name RegionLight
extends Node
## Tells GroundLight what stands on the map and which metal is hot. Used only while both the
## new land and the finished models are on.

## How far metal lights up the ground, counted in its own radius.
const GLOW_REACH := 4.0

var _light: GroundLight
## The meshes of each thing that throw a shadow, by its name.
var _parts: Dictionary[String, Array] = {}
var _piles: Dictionary[int, bool] = {}
## The names of those in a crowd that have a shadow.
var _crowd: Array = []


func _init(ground: Ground, sun: DirectionalLight3D) -> void:
	_light = GroundLight.new(ground.size_in_metres().x)
	add_child(_light)
	_light.shine_on(ground.material_override)
	GroundLight.warm(sun)


## Every pile throws a shadow, and glows by its heat. `lumps` has a mesh for each step of heat.
func show_piles(piles: Array, lumps: Array[Mesh]) -> void:
	var gone := _piles.duplicate()
	for pile: Dictionary in piles:
		gone.erase(pile.id)
		_piles[pile.id] = true
		var pile_name := "pile %d" % pile.id
		var place := SlagEffects.lump_place(pile)
		_light.show_glow(pile_name, place.origin, GLOW_REACH * SlagEffects.lump_radius(pile.size), pile.heat)
		_light.show_shadow(pile_name, lumps[pile.heat], place)
	for id: int in gone:
		_piles.erase(id)
		_light.forget("pile %d" % id)


func add_crater(at: Vector3, size: int) -> void:
	_light.add_crater(at, SlagEffects.crater_radius(size))


## Gives each of these a shadow, by its name, and forgets those that are no longer there. Comes
## with every drawn frame: what has not moved is not drawn again.
func show_things(things: Dictionary[String, Node3D]) -> void:
	for thing: String in _parts.keys():
		# A shield that is made anew can have the name of the one before it.
		if thing not in things or not _are_there(_parts[thing]):
			for number in _parts[thing].size():
				_light.forget("%s %d" % [thing, number])
			_parts.erase(thing)
	for thing in things:
		if thing not in _parts:
			_parts[thing] = _meshes_in(things[thing])
		for number in _parts[thing].size():
			var part: MeshInstance3D = _parts[thing][number]
			if part.is_visible_in_tree():
				_light.show_shadow("%s %d" % [thing, number], part.mesh, part.global_transform)
			else:
				_light.forget("%s %d" % [thing, number])


## The same for many things that share a mesh. Takes where each stands, by that mesh and its name.
func show_crowds(crowds: Dictionary[Mesh, Dictionary]) -> void:
	var here := []
	for mesh in crowds:
		for one: String in crowds[mesh]:
			here.append(one)
			_light.show_shadow(one, mesh, crowds[mesh][one])
	for one: String in _crowd:
		if one not in here:
			_light.forget(one)
	_crowd = here


## Whether none of these meshes has been freed.
static func _are_there(meshes: Array) -> bool:
	return meshes.all(func(mesh: Variant) -> bool: return is_instance_valid(mesh))


static func _meshes_in(thing: Node3D) -> Array:
	var meshes := thing.find_children("*", "MeshInstance3D", true, false)
	if thing is MeshInstance3D:
		meshes.append(thing)
	return meshes
