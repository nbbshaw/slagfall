//! Checks the smallest planets: pads, skew and type mix. `cargo run --release --example tiny`
use globe_core::{Ground, Kind, LocalMap, Planet, REGION_SIZE, RegionPos};

/// How far a tile is from square, in degrees, and its narrower width against nominal.
fn shape(planet: &Planet, at: RegionPos, x: i64, y: i64) -> (f64, f64) {
    let (a, d) = planet.tile_centre(at, x, y);
    let here = planet.direction(at.face, a, d);
    let step = |v: [f64; 3]| [v[0] - here[0], v[1] - here[1], v[2] - here[2]];
    let r = step(planet.direction(at.face, a + 2, d));
    let s = step(planet.direction(at.face, a, d + 2));
    let len = |v: [f64; 3]| v.iter().map(|c| c * c).sum::<f64>().sqrt();
    let dot = (0..3).map(|i| r[i] * s[i]).sum::<f64>() / len(r) / len(s);
    (
        dot.abs().asin().to_degrees(),
        len(r).min(len(s)) * planet.radius_tiles(),
    )
}

fn main() {
    for (size, seeds, least, most) in [(1, 600, 4, 2), (2, 200, 5, 24), (3, 80, 7, 54)] {
        let (mut skew, mut worst, mut narrow, mut pads) = (0.0, 0.0_f64, 1.0_f64, 0);
        let (mut wet, mut cliff, mut mix) = (0, 0, 0);
        for seed in 0..seeds {
            let planet = Planet::new(seed, size);
            let mut counts = [0; 7];
            for at in planet.regions() {
                counts[planet.kind(at) as usize] += 1;
                let map = LocalMap::generate(&planet, at);
                let (x, y) = map.landing_site;
                let (s, w) = shape(&planet, at, x as i64, y as i64);
                (skew, worst, narrow, pads) = (skew + s, worst.max(s), narrow.min(w), pads + 1);
                wet += u32::from(map.ground[y * REGION_SIZE + x] == Ground::MoltenSlag);
                let get = |x: usize, y: usize| i32::from(map.heights[y * REGION_SIZE + x]);
                cliff += u32::from((0..5).any(|i| {
                    [
                        (x - 3, y - 2 + i),
                        (x + 3, y - 2 + i),
                        (x - 2 + i, y - 3),
                        (x - 2 + i, y + 3),
                    ]
                    .into_iter()
                    .any(|(px, py)| (get(px, py) - get(x, y)).abs() > 256)
                }));
            }
            let kinds = Kind::ALL
                .iter()
                .filter(|&&k| counts[k as usize] > 0)
                .count();
            mix += u32::from(kinds >= least && counts.iter().all(|&c| c <= most));
        }
        let planet = Planet::new(0, size);
        let (mut tiles, mut bent) = (0, [0; 2]);
        for at in planet.regions().take(usize::from(size).pow(2)) {
            for i in 0..64 * 64 {
                let s = shape(&planet, at, i % 64, i / 64).0;
                tiles += 1;
                bent[0] += u32::from(s > 10.0);
                bent[1] += u32::from(s > 20.0);
            }
        }
        println!(
            "size {size}: pad skew average {:.1}, worst {worst:.1} degrees, narrowest {narrow:.2} | pad molten {:.1}%, cliff {:.1}% | tiles over 10 degrees off square {:.0}%, over 20 {:.0}% | meets the type target {:.0}% of seeds",
            skew / f64::from(pads),
            100.0 * f64::from(wet) / f64::from(pads),
            100.0 * f64::from(cliff) / f64::from(pads),
            100.0 * f64::from(bent[0]) / f64::from(tiles),
            100.0 * f64::from(bent[1]) / f64::from(tiles),
            100.0 * f64::from(mix) / seeds as f64
        );
    }
}
