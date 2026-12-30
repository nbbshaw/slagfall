//! Plays automatic players over many seeds and prints a report on the balance of the rules:
//!
//!     cargo run --release -p slagfall-sim --example balance
//!
//! It can also compare the shipped numbers with changed ones, without editing `game/data/`:
//!
//!     cargo run --release -p slagfall-sim --example balance -- phases.warning_seconds=60

#[path = "../tests/players/mod.rs"]
mod players;
#[path = "../tests/shipped/mod.rs"]
mod shipped;

use std::process::ExitCode;

use players::report::{Setup, report};

fn main() -> ExitCode {
    match Setup::read(std::env::args().skip(1)) {
        Ok(setup) => {
            print!("{}", report(&setup));
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
