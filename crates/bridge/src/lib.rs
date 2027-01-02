//! The library that Godot loads. It only passes calls through: game rules belong in `crates/sim`.

mod background;
mod planet;
mod progress;
mod save_file;
mod sim;
mod to_godot;

/// The one entry point Godot calls. Everything else in this crate stays free of unsafe code.
mod entry {
    #![allow(unsafe_code)]

    use godot::init::InitStage;
    use godot::prelude::*;

    struct SlagfallExtension;

    // SAFETY: nothing in this library bypasses the godot crate's own checks.
    #[gdextension]
    unsafe impl ExtensionLibrary for SlagfallExtension {
        fn on_stage_init(stage: InitStage) {
            // The automatic builds look for this line on every platform, and compare the
            // checksum at its end with crates/sim/tests/platform_check.json.
            if stage == InitStage::MainLoop {
                // It is left out when the game's rules are missing, so that such a build fails.
                match crate::sim::read_rules() {
                    Ok(_) => godot_print!(
                        "SLAGFALL_READY {} {}",
                        crate::describe_build(),
                        slagfall_sim::platform_check()
                    ),
                    Err(why) => godot_error!("SLAGFALL_FAILED {why}"),
                }
            }
        }

        fn on_stage_deinit(_stage: InitStage) {
            crate::background::stop_all();
        }
    }
}

/// For example "0.0.0 android aarch64 release".
fn describe_build() -> String {
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    format!(
        "{} {} {} {profile}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}
