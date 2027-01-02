//! Scratch: is a new building worth its metal? Plays every base player with every way to spend.
//! FALLS=8 worth seeds=120 from=700000 land=generated fighters.on=true > out.csv ; then worth.py
#![allow(dead_code)]
#[path = "../tests/players/mod.rs"]
mod players;
#[path = "../tests/shipped/mod.rs"]
mod shipped;
use players::{Fight, Move, Plan, Shelter, defend::Defend, play, report::Setup};
fn main() {
    let setup = Setup::read(std::env::args().skip(1)).unwrap();
    let rules = setup.changed.clone().unwrap_or_else(shipped::shipped_rules);
    let falls: u32 = std::env::var("FALLS").unwrap().parse().unwrap();
    let only = std::env::var("ONLY").ok();
    let rigs = rules.fighters.is_some();
    let base = Plan {
        shelter: Shelter::ByKind(2),
        moves: Move::ToSavePad,
        upgrades: &["tuned_dome", "braced_dome"],
        builds: false,
        fights: if rigs { Fight::Never } else { Fight::All },
        ..Plan::CAREFUL
    };
    // How it plays: with a wall, with more shields, out in the open, with beacons.
    let bases = [
        ("wall", true, base),
        ("shields", false, Plan { builds: true, ..base }),
        ("bold", true, Plan { shelter: Shelter::Never, upgrades: &["padded_suit", "plated_suit"], ..base }),
        ("beacon", true, Plan { reads_beacon: true, ..base }),
    ];
    // (name, guns, line, rigs with the free one, guns far out, powder for those). Ways with a new building go here.
    let spends: Vec<(&str, usize, bool, usize, usize, bool)> = vec![
        ("gun", 1, false, 1, 0, true), ("2 guns", 2, false, 1, 0, true), ("3 guns", 3, false, 1, 0, true),
        ("gun+rig", 1, false, 2, 0, true), ("2 guns+rig", 2, false, 2, 0, true),
        ("gun+line", 1, true, 1, 0, true), ("2 guns+line", 2, true, 1, 0, true), ("3 guns+line", 3, true, 1, 0, true),
        ("gun+rig+line", 1, true, 2, 0, true), ("2 guns+rig+line", 2, true, 2, 0, true),
        // Guns out of the outpost's reach: how many, and whether powder gets to them.
        ("far gun", 0, false, 1, 1, false), ("far gun+line", 0, true, 1, 1, true), ("far gun+line (no belt to it)", 0, true, 1, 1, false),
        ("far gun at wall", 0, false, 1, 1, false), ("far gun at wall+line", 0, true, 1, 1, true),
        ("2 guns+wall", 2, false, 1, 0, true), ("2 guns+wall+line", 2, true, 1, 0, true),
        ("gun+far gun at wall+wall", 1, false, 1, 1, false), ("gun+far gun at wall+wall+line", 1, true, 1, 1, true),
        ("far gun (stays)", 0, false, 1, 1, false),
        ("gun+far gun", 1, false, 1, 1, false), ("gun+far gun+line", 1, true, 1, 1, true), ("gun+far gun+line (no belt to it)", 1, true, 1, 1, false),
    ];
    let spends: Vec<_> = spends.into_iter()
        .filter(|one| rigs || one.3 < 2)
        .filter(|one| only.as_ref().is_none_or(|all| all.split(';').any(|name| name == one.0)))
        .collect();
    let seeds: Vec<u64> = (setup.from..)
        .filter(|&seed| rules.run_length(seed).unwrap().falls == falls)
        .take(setup.seeds as usize).collect();
    println!("seed,base,spend,alive,haul,metal,pad_lost,pad_lost_in_fall,downs,waves,left,guns,rigs_bought,rigs_lost,shields,charges,loaded,not_loaded,dry,pad_health,gun_time,gun_ready,gun_shoots,by_guns,by_rigs,by_crews,by_slag");
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| for _ in 0..std::thread::available_parallelism().map_or(4, usize::from) {
        scope.spawn(|| while let Some(&seed) = seeds.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let land = setup.land(seed);
            let mut out = String::new();
            for (style, walls, plan) in bases { for &(spend, guns, charges, fighters, far, far_powder) in &spends {
                let plan = Plan { charges, fighters: if rigs { fighters } else { 0 }, defends: Defend { guns, walls, routine: false, far, far_powder, far_stays: spend.contains("stays"), far_at_wall: spend.contains("at wall"), keeps_wall: spend.contains("+wall") }, ..plan };
                let r = play(plan, seed, &rules, land.clone());
                out += &format!("{seed},{style},{spend},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                    u32::from(r.survived), r.haul, r.metal, r.pad_lost_to_enemies, r.pad_lost_in_fall, r.downs(), r.waves,
                    r.enemies_left, r.guns, r.fighters, r.fighters_lost, r.shields, r.charges, r.loaded, r.not_loaded, r.dry, r.pad_health, r.gun_time, r.gun_ready, r.gun_shoots, r.wrecked_by_guns, r.wrecked_by_fighters, r.wrecked_by_crews, r.wrecked_by_slag);
            } }
            print!("{out}");
        });
    });
}
