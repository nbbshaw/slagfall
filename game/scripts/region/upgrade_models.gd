class_name UpgradeModels
extends RefCounted
## Finds the finished model of a crew or a shield with its upgrade.


## A new model of the thing with this upgrade, or without one if it is empty. An upgrade that has
## no finished model yet gets the usual one with the plain shape added. That shape is made for
## something `tall` metres high, and stands `middle` metres above the ground.
static func model(folder: String, thing: String, upgrade: String, down: String, tall: float, middle: float) -> Node3D:
	var fitted := folder + thing + ("_" + upgrade if upgrade != "" else "") + down + ".glb"
	if ResourceLoader.exists(fitted):
		return (load(fitted) as PackedScene).instantiate()
	var usual: Node3D = (load(folder + thing + down + ".glb") as PackedScene).instantiate()
	var parts := UpgradeParts.new()
	parts.scale = Vector3.ONE * tall / UpgradeParts.PERSON
	parts.position.y = middle
	parts.fit(upgrade)
	usual.add_child(parts)
	return usual
