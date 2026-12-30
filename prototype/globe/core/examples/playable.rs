//! The checks from crates/planet, counted for each region type. `cargo run --release --example playable`
use globe_core::{Ground, HEIGHT_PER_TILE, Kind, LocalMap, Planet, REGION_SIZE};

fn main() {
    let rows: Vec<_> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..4_u64)
            .map(|part| {
                s.spawn(move || {
                    let mut out = Vec::new();
                    for seed in (part..32).step_by(4) {
                        let planet = Planet::new(seed, 4);
                        for at in planet.regions() {
                            let map = LocalMap::generate(&planet, at);
                            let mut risk = map.fall_risk.clone();
                            risk.sort_unstable();
                            let tenth = risk.len() / 10;
                            let sum = |r: &[u8]| r.iter().map(|&v| u32::from(v)).sum::<u32>();
                            let quiet = sum(&risk[risk.len() - tenth..]) < sum(&risk[..tenth]) * 2;
                            let share = |g| {
                                map.ground.iter().filter(|&&t| t == g).count() * 2
                                    > map.ground.len()
                            };
                            let sea = map
                                .ground
                                .iter()
                                .filter(|&&t| t == Ground::MoltenSlag)
                                .count() as f64
                                / map.ground.len() as f64;
                            let (px, py) = map.landing_site;
                            let get =
                                |x: usize, y: usize| i32::from(map.heights[y * REGION_SIZE + x]);
                            let level = get(px, py);
                            let cliff = (0..5).any(|i| {
                                [
                                    (px - 3, py - 2 + i),
                                    (px + 3, py - 2 + i),
                                    (px - 2 + i, py - 3),
                                    (px - 2 + i, py + 3),
                                ]
                                .into_iter()
                                .any(|(x, y)| (get(x, y) - level).abs() > HEIGHT_PER_TILE)
                            });
                            let wet = map.ground[py * REGION_SIZE + px] == Ground::MoltenSlag;
                            out.push((
                                planet.kind(at),
                                quiet,
                                share(Ground::Rock),
                                cliff,
                                wet,
                                sea,
                            ));
                        }
                    }
                    out
                })
            })
            .collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    for kind in Kind::ALL {
        let mine: Vec<_> = rows.iter().filter(|r| r.0 == kind).collect();
        let n = mine.len() as f64;
        let p = |f: &dyn Fn(&&&(Kind, bool, bool, bool, bool, f64)) -> bool| {
            100.0 * mine.iter().filter(f).count() as f64 / n
        };
        println!(
            "{:<22} {n:4} regions | too little risk contrast {:3.0}% | mostly rock {:2.0}% | cliff at pad {:2.0}% | pad in molten slag {:2.0}% | molten {:2.0}%",
            kind.name(),
            p(&|r| r.1),
            p(&|r| r.2),
            p(&|r| r.3),
            p(&|r| r.4),
            100.0 * mine.iter().map(|r| r.5).sum::<f64>() / n
        );
    }
}
