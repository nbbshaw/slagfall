class_name Settings
## Keeps what the player chose in a file on this device. Each part of the game has a section
## of its own, and puts its values into effect itself.

## Tests write somewhere else.
static var path := "user://settings.cfg":
	set(value):
		path = value
		_file = null

static var _file: ConfigFile


## The saved value, or `default` when there is none or it is of another type.
static func read(section: String, key: String, default: Variant) -> Variant:
	var file := _open()
	if not file.has_section_key(section, key):
		return default
	var value: Variant = file.get_value(section, key)
	return value if default == null or typeof(value) == typeof(default) else default


## Saves a value at once.
static func write(section: String, key: String, value: Variant) -> void:
	_open().set_value(section, key, value)
	_save()


## Forgets everything in a section, so that its defaults apply again.
static func clear(section: String) -> void:
	if _open().has_section(section):
		_file.erase_section(section)
		_save()


static func _open() -> ConfigFile:
	if _file == null:
		_file = ConfigFile.new()
		if FileAccess.file_exists(path) and _file.load(path) != OK:
			push_warning("Some settings could not be read from " + path)
	return _file


static func _save() -> void:
	if _file.save(path) != OK:
		push_warning("The settings could not be saved to " + path)
