//! Writes the globe from two sides and one region as raw images, to judge the land by eye.
//! `cargo run --release --example picture -- SEED SIZE > planet.ppm`
use globe_core::{Kind, Planet};
use std::io::Write;

const S: usize = 560;

fn colour(kind: Kind) -> [f64; 3] {
    match kind {
        Kind::GlassDesert => [168., 156., 130.],
        Kind::SlagSea => [150., 44., 28.],
        Kind::FungusForest => [72., 104., 76.],
        Kind::PolarIce => [217., 221., 220.],
        Kind::Canyon => [138., 86., 62.],
        Kind::Megastructure => [128., 126., 134.],
        Kind::Caves => [72., 74., 88.],
    }
}

fn main() {
    let args: Vec<u64> = std::env::args()
        .skip(1)
        .map(|a| a.parse().unwrap())
        .collect();
    let planet = Planet::new(args[0], args[1] as u16);
    let mut pixels = vec![20_u8; S * 2 * S * 3];
    // Sample every tile once, then look tiles up by direction.
    let span = planet.half_span();
    let tiles = span as usize;
    let faces: Vec<Vec<globe_core::Sample>> = (0..6)
        .map(|f| {
            (0..tiles * tiles)
                .map(|i| {
                    planet.sample(
                        f,
                        2 * (i % tiles) as i64 + 1 - span,
                        2 * (i / tiles) as i64 + 1 - span,
                    )
                })
                .collect()
        })
        .collect();
    for (view, (yaw, tilt)) in [(0.5_f64, 0.45_f64), (3.6, -0.45)].into_iter().enumerate() {
        for py in 0..S {
            for px in 0..S {
                let x = (px as f64 / S as f64 - 0.5) * 2.1;
                let y = (0.5 - py as f64 / S as f64) * 2.1;
                let q = 1.0 - x * x - y * y;
                if q <= 0.0 {
                    continue;
                }
                let z = q.sqrt();
                let (y2, z2) = (
                    y * tilt.cos() + z * tilt.sin(),
                    z * tilt.cos() - y * tilt.sin(),
                );
                let d = [
                    x * yaw.cos() + z2 * yaw.sin(),
                    y2,
                    z2 * yaw.cos() - x * yaw.sin(),
                ];
                // region_at gives the face. Find the tile the same way at a finer grid.
                let fine = planet_tile(&planet, d);
                let here = faces[fine.0][fine.2 * tiles + fine.1];
                let left = faces[fine.0][fine.2 * tiles + fine.1.saturating_sub(1)];
                let up = faces[fine.0][fine.2.saturating_sub(1) * tiles + fine.1];
                let light = 1.0 + f64::from(2 * here.height - left.height - up.height) / 700.0;
                let light = light.clamp(0.45, 1.5) * (0.45 + 0.6 * z);
                let c = colour(here.kind);
                for i in 0..3 {
                    pixels[(py * S * 2 + view * S + px) * 3 + i] =
                        (c[i] * light).clamp(0., 255.) as u8;
                }
            }
        }
    }
    let mut out = std::io::stdout().lock();
    write!(out, "P6\n{} {}\n255\n", S * 2, S).unwrap();
    out.write_all(&pixels).unwrap();
}

fn planet_tile(planet: &Planet, d: [f64; 3]) -> (usize, usize, usize) {
    let at = planet.region_at(d);
    // Walk down from the region to the nearest tile by comparing directions.
    let (mut best, mut score) = ((0, 0), -2.0);
    let (mut cx, mut cy, mut step) = (32_i64, 32_i64, 16_i64);
    while step > 0 {
        for y in [cy - step, cy, cy + step] {
            for x in [cx - step, cx, cx + step] {
                let (x, y) = (x.clamp(0, 63), y.clamp(0, 63));
                let (a, b) = planet.tile_centre(at, x, y);
                let v = planet.direction(at.face, a, b);
                let dot = v[0] * d[0] + v[1] * d[1] + v[2] * d[2];
                if dot > score {
                    score = dot;
                    best = (x, y);
                }
            }
        }
        (cx, cy) = best;
        step /= 2;
    }
    (
        at.face as usize,
        at.x as usize * 64 + best.0 as usize,
        at.y as usize * 64 + best.1 as usize,
    )
}
