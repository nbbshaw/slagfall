//! Measures the prototype: type mix, stretch, speed. `cargo run --release --example survey`
use globe_core::{Kind, LocalMap, Planet, REGION_SIZE};
use std::time::Instant;

fn main() {
    for size in [1_u16, 2, 3, 4, 6, 8, 12] {
        let seeds = (1200 / (u64::from(size) * u64::from(size))).clamp(16, 400);
        let parts: Vec<_> = std::thread::scope(|s| {
            let hands: Vec<_> = (0..4)
                .map(|part| {
                    s.spawn(move || {
                        let mut out = Vec::new();
                        for seed in (part..seeds).step_by(4) {
                            let planet = Planet::new(seed, size);
                            let mut counts = [0_u32; 7];
                            let mut weak = 0;
                            for at in planet.regions() {
                                let (kind, share) = planet.kind_share(at);
                                counts[kind as usize] += 1;
                                weak += u32::from(share < 26);
                            }
                            out.push((counts, weak));
                        }
                        out
                    })
                })
                .collect();
            hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        let total = f64::from(size) * f64::from(size) * 6.0 * seeds as f64;
        let share = |k: Kind| {
            100.0
                * parts
                    .iter()
                    .map(|p| f64::from(p.0[k as usize]))
                    .sum::<f64>()
                / total
        };
        let whole = parts.iter().filter(|p| p.0.iter().all(|&c| c > 0)).count();
        let weak: u32 = parts.iter().map(|p| p.1).sum();
        print!(
            "size {size:2} ({:4} regions, {seeds} seeds):",
            6 * size * size
        );
        for kind in Kind::ALL {
            print!(" {:?} {:.0}%", kind, share(kind));
        }
        println!(
            " | all seven on {:.0}% | under 40% own kind {:.0}%",
            100.0 * whole as f64 / seeds as f64,
            100.0 * f64::from(weak) / total
        );
    }
    for size in [1_u16, 2, 4, 8] {
        let planet = Planet::new(1, size);
        let span = planet.half_span();
        let (mut low, mut high, mut skew) = (f64::MAX, 0.0_f64, 0.0_f64);
        let nominal = 1.0 / planet.radius_tiles();
        for y in (1 - span..span).step_by(2 * (span as usize / 32)) {
            for x in (1 - span..span).step_by(2 * (span as usize / 32)) {
                let a = planet.direction(0, x, y);
                let step = |b: [f64; 3]| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let (r, d) = (
                    step(planet.direction(0, x + 2, y)),
                    step(planet.direction(0, x, y + 2)),
                );
                let len = |v: [f64; 3]| v.iter().map(|c| c * c).sum::<f64>().sqrt();
                for v in [r, d] {
                    low = low.min(len(v) / nominal);
                    high = high.max(len(v) / nominal);
                }
                let dot = (0..3).map(|i| r[i] * d[i]).sum::<f64>() / len(r) / len(d);
                skew = skew.max(dot.abs().asin().to_degrees());
            }
        }
        println!(
            "size {size}: tile width {low:.2} to {high:.2} of nominal, worst corner {skew:.0} degrees off square"
        );
    }
    for (name, margin) in [("region", 0), ("region with scenery", REGION_SIZE)] {
        let planet = Planet::new(1, 4);
        let start = Instant::now();
        let mut sum = 0;
        for at in planet.regions().take(24) {
            sum ^= LocalMap::with_margin(&planet, at, margin).checksum();
        }
        println!(
            "{name}: {:.2} ms each ({sum:x})",
            start.elapsed().as_secs_f64() * 1000.0 / 24.0
        );
    }
}
