class_name DepositShape
extends Node3D
## A few plain stones where goods lie in the ground, with what is left.

const STONES := 5

var label := MapLabel.new("", 3.5, true)

var _stones := Node3D.new()


func _init(deposit: Dictionary) -> void:
	position = Ground.to_world(deposit.x, deposit.y)
	for index in STONES:
		var stone := PrismMesh.new()
		stone.size = Vector3(1.8, 1.2 + 0.3 * (index % 3), 1.6)
		var drawn := Shapes.shape(stone, Palette.SPORES, true)
		var turn := TAU * index / STONES
		drawn.position = Vector3(cos(turn) * 2.3, 0.5, sin(turn) * 2.3)
		drawn.rotation.y = turn * 2.0
		_stones.add_child(drawn)
	label.gives_way = true
	add_child(_stones)
	add_child(label)


func update(deposit: Dictionary) -> void:
	# A drill hides the stones, and says itself when there is nothing left.
	_stones.visible = deposit.building == null
	label.visible = deposit.building == null
	label.text = ChainWords._tr("chains.map.empty") if deposit.left == 0 else "%s %d" % [
			ChainWords.goods(deposit.goods).capitalize(), deposit.left]
