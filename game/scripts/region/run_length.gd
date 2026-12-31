class_name RunLength
## Says how many falls a map has, while maps have lengths of their own. See "The length of a
## run" in crates/sim/FORMATS.md.


## A few words for what `SlagfallSim.run_length` gives, or nothing while the trial is off.
static func words(length: Dictionary) -> String:
	if length.is_empty():
		return ""
	return TranslationServer.translate("screen.length." + length.kind).format({"falls": length.falls})
