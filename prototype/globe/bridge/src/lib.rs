//! Lets Godot read the prototype planet. Slow work runs on its own threads.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use globe_core::{Ground, Kind, LocalMap, Planet, REGION_SIZE, RegionPos, Sample};
use godot::prelude::*;

/// Metres in one height unit: a tile is 4 metres wide and 256 units.
const HEIGHT_METRES: f32 = 4.0 / 256.0;
const TILE_METRES: f64 = 4.0;

struct SlagfallGlobe;

// SAFETY: nothing in this library bypasses the godot crate's own checks.
#[gdextension]
unsafe impl ExtensionLibrary for SlagfallGlobe {}

type Rgb = [u8; 3];

/// Small planets are drawn with lower hills, or canyons and peaks would hide the round shape.
/// The local map always has its full height.
fn relief(planet: &Planet) -> f64 {
    (f64::from(planet.size()) / 4.0).min(1.0)
}

fn kind_colour(kind: Kind) -> Rgb {
    match kind {
        Kind::GlassDesert => [164, 152, 128],
        Kind::SlagSea => [150, 40, 26],
        Kind::FungusForest => [70, 102, 76],
        Kind::PolarIce => [217, 216, 210],
        Kind::Canyon => [138, 82, 58],
        Kind::Megastructure => [128, 126, 134],
        Kind::Caves => [74, 76, 92],
    }
}

fn mix(a: Rgb, b: Rgb, part: f32) -> Rgb {
    [0, 1, 2].map(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * part) as u8)
}

/// Keeps the region type's colour on the local map, so both screens read alike.
fn ground_colour(ground: Ground, kind: Kind) -> Rgb {
    match ground {
        Ground::MoltenSlag => kind_colour(Kind::SlagSea),
        Ground::Rock => mix(kind_colour(kind), [31, 37, 43], 0.45),
        Ground::OldSlag => mix(kind_colour(kind), [31, 37, 43], 0.65),
        _ => kind_colour(kind),
    }
}

fn colour(rgb: Rgb) -> Color {
    Color::from_rgba8(rgb[0], rgb[1], rgb[2], 255)
}

struct Face {
    points: Vec<Vector3>,
    colours: Vec<Color>,
    places: Vec<Vector2>,
}

struct Patch {
    flat: Vec<Vector3>,
    round: Vec<f32>,
    colours: Vec<Color>,
    side: usize,
    land_ms: f64,
    total_ms: f64,
    pad: Vector3,
}

enum Job {
    Globe(Vec<Face>, f64),
    Patch(Patch),
}

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct PlanetLink {
    planet: Option<Arc<Planet>>,
    jobs: Vec<Receiver<Job>>,
}

fn globe_face(planet: &Planet, face: u8, cells: i64) -> Face {
    let span = planet.half_span();
    let side = cells + 1;
    let count = (side * side) as usize;
    let mut out = Face {
        points: Vec::with_capacity(count),
        colours: Vec::with_capacity(count),
        places: Vec::with_capacity(count),
    };
    let radius = planet.radius_tiles() * TILE_METRES;
    for y in 0..side {
        for x in 0..side {
            let (across, down) = (2 * span * x / cells - span, 2 * span * y / cells - span);
            let Sample { height, kind } = planet.sample(face, across, down);
            let d = planet.direction(face, across, down);
            let r = radius + f64::from(height) * f64::from(HEIGHT_METRES) * relief(planet);
            out.points.push(Vector3::new(
                (d[0] * r) as f32,
                (d[1] * r) as f32,
                (d[2] * r) as f32,
            ));
            out.colours.push(colour(kind_colour(kind)));
            out.places.push(Vector2::new(
                (x * i64::from(planet.size())) as f32 / cells as f32,
                (y * i64::from(planet.size())) as f32 / cells as f32,
            ));
        }
    }
    out
}

/// Right, up and back for a region, matching a map whose up is north on this face.
fn frame(planet: &Planet, at: RegionPos) -> [[f64; 3]; 3] {
    let middle = REGION_SIZE as i64 / 2;
    let (a, d) = planet.tile_centre(at, middle, middle);
    let (a, d) = (a - 1, d - 1); // The corner shared by the four middle tiles.
    let up = planet.direction(at.face, a, d);
    let east = planet.direction(at.face, a + 16, d);
    let south = planet.direction(at.face, a, d + 16);
    let dot = |u: [f64; 3], v: [f64; 3]| (0..3).map(|i| u[i] * v[i]).sum::<f64>();
    let unit = |v: [f64; 3]| {
        let length = dot(v, v).sqrt();
        v.map(|c| c / length)
    };
    let level = |v: [f64; 3]| {
        let lift = dot(v, up);
        unit([0, 1, 2].map(|i| v[i] - up[i] * lift))
    };
    // Tiles are skewed near the corners of a face. Share the error between both axes.
    let (e, s) = (level(east), level(south));
    let sum = unit([0, 1, 2].map(|i| e[i] + s[i]));
    let cross = |u: [f64; 3], v: [f64; 3]| {
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    };
    let side = cross(up, sum);
    let right = unit([0, 1, 2].map(|i| sum[i] + side[i]));
    [right, up, cross(right, up)]
}

fn patch(planet: &Planet, at: RegionPos) -> Patch {
    let start = Instant::now();
    // A face's grid can only be extended by a quarter turn in all.
    let margin = match planet.size() {
        1 => REGION_SIZE / 4,
        2 => REGION_SIZE / 2,
        _ => REGION_SIZE,
    };
    let inner = LocalMap::generate(planet, at);
    let land = LocalMap::with_margin(planet, at, margin);
    let land_ms = start.elapsed().as_secs_f64() * 1000.0;

    let side = REGION_SIZE + 2 * margin;
    let radius = planet.radius_tiles() * TILE_METRES;
    let axes = frame(planet, at);
    let mut out = Patch {
        flat: Vec::with_capacity(side * side),
        round: Vec::with_capacity(side * side * 3),
        colours: Vec::with_capacity(side * side),
        side,
        land_ms,
        total_ms: 0.0,
        pad: Vector3::ZERO,
    };
    let middle = REGION_SIZE as f32 / 2.0 - 0.5;
    let inside = margin..margin + REGION_SIZE;
    for y in 0..side {
        for x in 0..side {
            let (tx, ty) = (x as i64 - margin as i64, y as i64 - margin as i64);
            let (height, ground) = if inside.contains(&x) && inside.contains(&y) {
                let index = ty as usize * REGION_SIZE + tx as usize;
                (inner.heights[index], inner.ground[index])
            } else {
                (land.heights[y * side + x], land.ground[y * side + x])
            };
            let (across, down) = planet.tile_centre(at, tx, ty);
            let kind = planet.sample(at.face, across, down).kind;
            let lift = f32::from(height) * HEIGHT_METRES;
            out.flat.push(Vector3::new(
                (tx as f32 - middle) * 4.0,
                lift,
                (ty as f32 - middle) * 4.0,
            ));
            let d = planet.direction(at.face, across, down);
            let r = radius + f64::from(lift) * relief(planet);
            for (i, axis) in axes.iter().enumerate() {
                let part = (0..3).map(|j| axis[j] * d[j]).sum::<f64>() * r;
                out.round
                    .push((if i == 1 { part - radius } else { part }) as f32);
            }
            out.colours.push(colour(ground_colour(ground, kind)));
        }
    }
    let (px, py) = inner.landing_site;
    out.pad = out.flat[(py + margin) * side + px + margin];
    out.total_ms = start.elapsed().as_secs_f64() * 1000.0;
    out
}

fn place(at: Vector3i) -> RegionPos {
    RegionPos {
        face: at.z as u8,
        x: at.x as u16,
        y: at.y as u16,
    }
}

#[godot_api]
impl PlanetLink {
    /// Starts making a planet. Its globe arrives through `poll`.
    #[func]
    fn start_planet(&mut self, seed: i64, size: i64, cells: i64) {
        let planet = Arc::new(Planet::new(seed as u64, size.clamp(1, 16) as u16));
        self.planet = Some(planet.clone());
        self.jobs.clear();
        let (send, receive) = channel();
        self.jobs.push(receive);
        std::thread::spawn(move || {
            let start = Instant::now();
            let faces = std::thread::scope(|scope| {
                let planet = &planet;
                let hands: Vec<_> = (0..6)
                    .map(|face| scope.spawn(move || globe_face(planet, face, cells)))
                    .collect();
                hands
                    .into_iter()
                    .filter_map(|hand| hand.join().ok())
                    .collect()
            });
            // Nobody is listening if another planet was asked for in the meantime.
            let _ = send.send(Job::Globe(faces, start.elapsed().as_secs_f64() * 1000.0));
        });
    }

    /// Starts making one region's local map with the land around it.
    #[func]
    fn start_region(&mut self, at: Vector3i) {
        let Some(planet) = self.planet.clone() else {
            return;
        };
        let (send, receive) = channel();
        self.jobs.push(receive);
        std::thread::spawn(move || {
            let _ = send.send(Job::Patch(patch(&planet, place(at))));
        });
    }

    /// The next finished piece of work, or an empty dictionary.
    #[func]
    fn poll(&mut self) -> VarDictionary {
        let mut out = VarDictionary::new();
        let Some((index, job)) = self
            .jobs
            .iter()
            .enumerate()
            .find_map(|(i, job)| job.try_recv().ok().map(|done| (i, done)))
        else {
            return out;
        };
        self.jobs.remove(index);
        match job {
            Job::Globe(faces, ms) => {
                let mut list = VarArray::new();
                for face in faces {
                    let mut entry = VarDictionary::new();
                    entry.set("points", &PackedVector3Array::from(face.points));
                    entry.set("colours", &PackedColorArray::from(face.colours));
                    entry.set("places", &PackedVector2Array::from(face.places));
                    list.push(&entry.to_variant());
                }
                out.set("globe", &list);
                out.set("ms", ms);
            }
            Job::Patch(patch) => {
                out.set("flat", &PackedVector3Array::from(patch.flat));
                out.set("round", &PackedFloat32Array::from(patch.round));
                out.set("colours", &PackedColorArray::from(patch.colours));
                out.set("side", patch.side as i64);
                out.set("pad", patch.pad);
                out.set("ms", patch.total_ms);
                out.set("land_ms", patch.land_ms);
            }
        }
        out
    }

    #[func]
    fn radius(&self) -> f64 {
        self.planet
            .as_ref()
            .map_or(0.0, |planet| planet.radius_tiles() * TILE_METRES)
    }

    /// The region under a direction from the planet's centre, as x, y and face.
    #[func]
    fn region_at(&self, direction: Vector3) -> Vector3i {
        let Some(planet) = &self.planet else {
            return Vector3i::ZERO;
        };
        let at = planet.region_at([direction.x, direction.y, direction.z].map(f64::from));
        Vector3i::new(i32::from(at.x), i32::from(at.y), i32::from(at.face))
    }

    #[func]
    fn region_name(&self, at: Vector3i) -> GString {
        self.planet.as_ref().map_or(GString::new(), |planet| {
            planet.kind(place(at)).name().into()
        })
    }

    /// Where a region's local map sits on the globe. Its origin is on the surface, x is the
    /// map's right, y is up and z is the map's down.
    #[func]
    fn region_frame(&self, at: Vector3i) -> Transform3D {
        let Some(planet) = &self.planet else {
            return Transform3D::IDENTITY;
        };
        let [right, up, back] =
            frame(planet, place(at)).map(|v| Vector3::new(v[0] as f32, v[1] as f32, v[2] as f32));
        let radius = (planet.radius_tiles() * TILE_METRES) as f32;
        Transform3D::new(Basis::from_cols(right, up, back), up * radius)
    }

    /// Time to make one bare region on this device, averaged over 24 on one thread.
    #[func]
    fn time_region_ms(&self) -> f64 {
        let Some(planet) = &self.planet else {
            return 0.0;
        };
        let start = Instant::now();
        let sum = planet
            .regions()
            .take(24)
            .fold(0, |sum, at| sum ^ LocalMap::generate(planet, at).checksum());
        std::hint::black_box(sum);
        start.elapsed().as_secs_f64() * 1000.0 / 24.0
    }
}
