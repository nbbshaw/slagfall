class_name PlanetLink
extends Node
## The only script that talks to the Rust planet. Hands over each piece of land as it is ready.

signal globe_ready(globe: Dictionary)
signal land_ready(land: Dictionary)
signal globe_failed
signal land_failed

const PLANET_CLASS := &"SlagfallPlanet"

## What never changes about the planet: `seed`, `size`, `radius` in metres, `landing_region` and
## `regions`. Each region has `index`, `face`, `x`, `y`, `kind` and the indexes of its `neighbours`.
var facts := {}

## Makes a new planet, or returns null when the Rust library is not loaded.
## Tests replace this with a stand-in.
var make_planet := func() -> Object:
	return ClassDB.instantiate(PLANET_CLASS) if ClassDB.class_exists(PLANET_CLASS) else null

var _planet: Object


## Starts making a planet's globe. Returns whether the seed and size can be used.
func start(planet_seed: String, size: int) -> bool:
	facts = {}
	_planet = make_planet.call()
	if _planet == null:
		return false
	var problem: String = _planet.start(planet_seed, size)
	if not problem.is_empty():
		push_warning(problem)
		_planet = null
		return false
	facts = _planet.facts()
	return true


## Starts making the land of one region and forgets any other that is not ready yet.
func start_land(region: int) -> void:
	if _planet == null or not _planet.start_region(region):
		land_failed.emit()


## The region under a direction from the planet's centre.
func region_towards(direction: Vector3) -> int:
	return _planet.region_towards(direction) if _planet != null else -1


## Where a region's map lies on the globe, with its origin in the middle of the region.
func region_frame(region: int) -> Transform3D:
	return _planet.region_frame(region) if _planet != null else Transform3D.IDENTITY


func _process(_delta: float) -> void:
	if _planet == null:
		return
	var done: Dictionary = _planet.poll()
	match done.get("type"):
		"globe":
			globe_ready.emit(done)
		"region":
			land_ready.emit(done)
		"globe_failed":
			globe_failed.emit()
		"region_failed":
			land_failed.emit()
