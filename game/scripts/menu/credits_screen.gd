class_name CreditsScreen
extends OverlayScreen
## Who made what is in the game, and under which licence. Art and sound come from
## CREDITS.csv, and the engine's parts from Godot itself, so neither is listed twice.

const ASSETS := "res://CREDITS.csv"
const OURS := "Slagfall contributors"
## The Rust libraries inside the game: who holds the copyright, and the licence we use them under.
## A test compares this with Cargo.lock.
const LIBRARIES: Dictionary[String, Array] = {
	"glam": ["Cameron Hart", "MIT"],
	"godot-rust": ["godot-rust contributors", "MPL-2.0"],
	"itoa": ["David Tolnay", "MIT"],
	"libc": ["The Rust Project Developers", "MIT"],
	"memchr": ["Andrew Gallant", "MIT"],
	"serde": ["Erick Tryzelaar and David Tolnay", "MIT"],
	"serde_json": ["Erick Tryzelaar and David Tolnay", "MIT"],
	"zmij": ["David Tolnay", "MIT"],
}
const LIBRARY_SOURCE := "https://crates.io/crates/"


func _ready() -> void:
	super()
	_add_label("menu.credits.game")
	var assets := _assets()
	_add_heading("menu.credits.others")
	_add_assets(assets.filter(func(asset: Dictionary) -> bool: return asset.author != OURS))
	_add_heading("menu.credits.ours")
	_add_label("menu.credits.ai")
	_add_assets(assets.filter(func(asset: Dictionary) -> bool: return asset.author == OURS))
	_add_heading("menu.credits.software")
	_add_label("menu.credits.godot")
	for library in LIBRARIES:
		_add_label(tr("menu.credits.library").format({
			"name": library, "author": LIBRARIES[library][0], "licence": LIBRARIES[library][1],
			"source": LIBRARY_SOURCE + ("godot" if library == "godot-rust" else library)}))
	var more := _add_button("Licences", "menu.credits.licences")
	more.pressed.connect(_show_licences.bind(more))


func _add_assets(assets: Array) -> void:
	for asset: Dictionary in assets:
		_add_label(tr("menu.credits.asset_ai" if asset.ai_made == "yes" else "menu.credits.asset").format(asset))


## The rows of the credits file.
static func _assets() -> Array[Dictionary]:
	var rows: Array[Dictionary] = []
	var file := FileAccess.open(ASSETS, FileAccess.READ)
	var columns := file.get_csv_line()
	while not file.eof_reached():
		var line := file.get_csv_line()
		if line.size() != columns.size():
			continue
		var row := {}
		for number in columns.size():
			row[columns[number]] = line[number]
		rows.append(row)
	return rows


## Adds the copyright of every part of the engine, and the whole text of every licence.
## This is long, so it is only made when someone asks for it.
func _show_licences(button: Button) -> void:
	button.hide()
	_back.grab_focus()
	_add_heading("menu.credits.parts")
	for part in Engine.get_copyright_info():
		var holders: Array[String] = []
		var licences: Array[String] = []
		for piece: Dictionary in part.parts:
			for holder: String in piece.copyright:
				if holder not in holders:
					holders.append(holder)
			if piece.license not in licences:
				licences.append(piece.license)
		_add_label("%s\n© %s\n%s" % [part.name, "\n© ".join(holders), "\n".join(licences)])
	var texts := Engine.get_license_info()
	for licence: String in texts:
		# The two names mean the same licence.
		_add_heading("Expat (MIT)" if licence == "Expat" else licence)
		_add_label(texts[licence])
