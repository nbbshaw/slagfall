//! `SlagfallPlanet`, the class through which the game draws a planet. Everything here is for
//! drawing and taps, so no rule may use it. `FORMATS.md` in `crates/planet` describes the numbers.
//!
//! The slow work runs on its own threads, in plain Rust. Godot's own types are only made in calls
//! from Godot.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use godot::prelude::*;
use slagfall_planet::drawing::{direction, radius_in_tiles, region_towards, tile_towards};
use slagfall_planet::{
    Ground, HEIGHT_PER_TILE, Place, Planet, PlanetSize, REGION_SIZE, RegionId, RegionKind, Side,
    Surface,
};

/// Godot draws one metre as one unit.
const TILE_METRES: f64 = 4.0;
const HEIGHT_METRES: f64 = TILE_METRES / HEIGHT_PER_TILE as f64;
const REGION_TILES: i32 = REGION_SIZE as i32;

/// The globe shows land as rock when it rises this much for each unit across. A globe has fewer
/// points than tiles, which smooths it, so this is less than on a region's own map.
const GLOBE_ROCK_SLOPE: f64 = 0.5;

type Point = [f64; 3];

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct SlagfallPlanet {
    planet: Option<Arc<Planet>>,
    globe: Option<Receiver<Globe>>,
    region: Option<Receiver<RegionMesh>>,
}

#[godot_api]
impl SlagfallPlanet {
    /// Chooses the planet and starts making its globe, which arrives through `poll`. Returns an
    /// empty text, or what went wrong.
    #[func]
    fn start(&mut self, seed: GString, size: i64) -> GString {
        let text = seed.to_string();
        // Simulation shows seeds with a sign.
        let number = text
            .parse::<i64>()
            .map(i64::cast_unsigned)
            .or_else(|_| text.parse::<u64>());
        let Ok(number) = number else {
            return GString::from(&format!("not a seed: {text}"));
        };
        let Some(size) = PlanetSize::ALL.into_iter().find(|&own| own as i64 == size) else {
            return GString::from(&format!("not a planet size: {size}"));
        };
        let planet = Arc::new(Planet::new(number, size));
        self.planet = Some(planet.clone());
        self.region = None;
        self.globe = Some(in_background(move || Globe::new(&planet)));
        GString::new()
    }

    /// What never changes about the planet, or an empty dictionary before the start.
    #[func]
    fn facts(&self) -> VarDictionary {
        let mut out = VarDictionary::new();
        let Some(planet) = &self.planet else {
            return out;
        };
        let size = planet.size();
        let index = |at| size.index(at).map_or(-1, |index| index as i64);
        let regions: Array<VarDictionary> = size
            .regions()
            .zip(planet.kinds())
            .map(|(at, &kind)| {
                let neighbours: PackedInt64Array = Side::ALL
                    .into_iter()
                    .filter_map(|side| size.neighbour(at, side))
                    .map(|crossing| index(crossing.to))
                    .collect();
                let mut region = VarDictionary::new();
                region.set("index", index(at));
                region.set("face", i64::from(at.face));
                region.set("x", i64::from(at.x));
                region.set("y", i64::from(at.y));
                region.set("kind", kind as i64);
                region.set("neighbours", &neighbours);
                region
            })
            .collect();
        out.set(
            "seed",
            &GString::from(&planet.seed().cast_signed().to_string()),
        );
        out.set("size", size as i64);
        out.set("landing_region", index(planet.landing_region()));
        out.set("radius", radius(size));
        out.set("regions", &regions);
        out
    }

    /// The index of the region under a direction from the planet's centre, or -1 before the start.
    #[func]
    fn region_towards(&self, towards: Vector3) -> i64 {
        self.planet.as_ref().map_or(-1, |planet| {
            let size = planet.size();
            let at = region_towards(size, [towards.x, towards.y, towards.z].map(f64::from));
            size.index(at).map_or(-1, |index| index as i64)
        })
    }

    /// Where a region's map lies on the globe. The origin is the middle of the region, on the
    /// planet's surface at height 0. `x` is the map's right, `y` is up and `z` is the map's down.
    #[func]
    fn region_frame(&self, index: i64) -> Transform3D {
        let Some((planet, at)) = self.find(index) else {
            return Transform3D::IDENTITY;
        };
        let [right, up, down] = frame(planet.size(), at).map(vector);
        Transform3D::new(
            Basis::from_cols(right, up, down),
            up * radius(planet.size()) as f32,
        )
    }

    /// Starts making the land of one region and around it, which arrives through `poll`. Land that
    /// was asked for before and has not arrived is dropped. Returns whether there is such a region.
    #[func]
    fn start_region(&mut self, index: i64) -> bool {
        let Some((planet, at)) = self.find(index) else {
            return false;
        };
        self.region = Some(in_background(move || RegionMesh::new(&planet, at)));
        true
    }

    /// The next piece of finished work, or an empty dictionary. Its `type` is `globe`, `region`,
    /// `globe_failed` or `region_failed`.
    #[func]
    fn poll(&mut self) -> VarDictionary {
        if let Some(done) = take(&mut self.globe) {
            return done.map_or_else(|| typed("globe_failed"), Globe::into_dictionary);
        }
        if let Some(done) = take(&mut self.region) {
            return done.map_or_else(|| typed("region_failed"), RegionMesh::into_dictionary);
        }
        VarDictionary::new()
    }
}

impl SlagfallPlanet {
    fn find(&self, index: i64) -> Option<(Arc<Planet>, RegionId)> {
        let planet = self.planet.clone()?;
        let at = planet.size().regions().nth(usize::try_from(index).ok()?)?;
        Some((planet, at))
    }
}

/// Runs work on its own thread. If the thread stops early or cannot start, the receiver finds
/// that nobody will answer.
fn in_background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (send, receive) = channel();
    let started = thread::Builder::new().spawn(move || {
        // Nobody listens any more if something else was asked for in the meantime.
        let _ = send.send(work());
    });
    if let Err(why) = started {
        godot_error!("No thread for the planet: {why}");
    }
    receive
}

/// `None` while there is nothing to take, `Some(None)` if the work failed.
fn take<T>(job: &mut Option<Receiver<T>>) -> Option<Option<T>> {
    let done = match job.as_ref()?.try_recv() {
        Ok(done) => Some(done),
        Err(TryRecvError::Disconnected) => None,
        Err(TryRecvError::Empty) => return None,
    };
    *job = None;
    Some(done)
}

fn typed(kind: &str) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("type", kind);
    out
}

fn radius(size: PlanetSize) -> f64 {
    radius_in_tiles(size) * TILE_METRES
}

/// Small planets are drawn with lower hills, or their canyons would hide the round shape. A
/// region's own map always has the full height.
fn relief(size: PlanetSize) -> f64 {
    f64::from(size.regions_per_edge()) / f64::from(PlanetSize::Large.regions_per_edge())
}

fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn minus(a: Point, b: Point) -> Point {
    [0, 1, 2].map(|i| a[i] - b[i])
}

fn unit(v: Point) -> Point {
    let length = dot(v, v).sqrt();
    v.map(|part| part / length)
}

fn vector(v: Point) -> Vector3 {
    Vector3::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

/// Every region here comes from the planet itself.
fn known<T>(found: Option<T>) -> T {
    found.expect("the region is on the planet")
}

/// Two triangles for each cell of a square grid of points, turned so that Godot sees them from
/// above.
fn grid_indices(side: usize) -> Vec<i32> {
    let mut out = Vec::with_capacity((side - 1) * (side - 1) * 6);
    for y in 0..side - 1 {
        for x in 0..side - 1 {
            let i = (y * side + x) as i32;
            let below = i + side as i32;
            out.extend([i, i + 1, below, i + 1, below + 1, below]);
        }
    }
    out
}

/// Right, up and down of a region's map, as directions on the globe.
fn frame(size: PlanetSize, at: RegionId) -> [Point; 3] {
    let middle = REGION_TILES / 2;
    let towards = |x, y| direction(size, known(size.tile_corner(at, x, y)));
    let up = towards(middle, middle);
    let level = |v: Point| {
        let lift = dot(v, up);
        unit([0, 1, 2].map(|i| v[i] - up[i] * lift))
    };
    let right = level(towards(middle + 8, middle));
    let down = level(towards(middle, middle + 8));
    // Tiles are skewed near the corners of a face. Share the error between both axes.
    let between = unit([0, 1, 2].map(|i| right[i] + down[i]));
    let aside = cross(up, between);
    let right = unit([0, 1, 2].map(|i| between[i] + aside[i]));
    [right, up, cross(right, up)]
}

/// One face of the cube, as part of the globe.
struct Face {
    middle: Point,
    points: Vec<Vector3>,
    normals: Vec<Vector3>,
    /// Metres from the face's upper left corner, measured along the ground.
    places: Vec<Vector2>,
    ground: Vec<u8>,
}

struct Globe {
    size: PlanetSize,
    cells: i32,
    faces: Vec<Face>,
}

impl Globe {
    /// Cells along each edge of a face. Every size's borders between regions fall between cells.
    fn cells(size: PlanetSize) -> i32 {
        match size {
            PlanetSize::Tiny => 64,
            _ => 96,
        }
    }

    fn new(planet: &Planet) -> Self {
        let size = planet.size();
        let cells = Self::cells(size);
        let surface = &planet.surface();
        let faces = thread::scope(|scope| {
            let hands: Vec<_> = (0..6)
                .map(|face| scope.spawn(move || Face::new(surface, face, cells)))
                .collect();
            hands
                .into_iter()
                .map(|hand| hand.join().expect("a face of the globe is made"))
                .collect()
        });
        Self { size, cells, faces }
    }

    fn into_dictionary(self) -> VarDictionary {
        let mut out = typed("globe");
        let faces: Array<VarDictionary> = self
            .faces
            .into_iter()
            .map(|face| {
                let mut entry = VarDictionary::new();
                entry.set("middle", vector(face.middle));
                entry.set("points", &PackedVector3Array::from(face.points));
                entry.set("normals", &PackedVector3Array::from(face.normals));
                entry.set("places", &PackedVector2Array::from(face.places));
                entry.set("ground", &PackedByteArray::from(face.ground));
                entry
            })
            .collect();
        let side = self.cells as usize + 1;
        out.set("faces", &faces);
        out.set("side", side as i64);
        out.set("indices", &PackedInt32Array::from(grid_indices(side)));
        let span = f64::from(self.size.half_span()) * TILE_METRES;
        out.set("cell_metres", span / f64::from(self.cells));
        out
    }
}

impl Face {
    fn new(surface: &Surface, face: u8, cells: i32) -> Self {
        let size = surface.size();
        let half = size.half_span();
        let along = |i: i32| 2 * half * i / cells - half;
        // One more point on every side, so that normals match across the edge of the face.
        let side = (cells + 3) as usize;
        let mut looks = Vec::with_capacity(side * side);
        let mut points = Vec::with_capacity(side * side);
        for y in -1..=cells + 1 {
            for x in -1..=cells + 1 {
                let place = Place {
                    face,
                    across: along(x),
                    down: along(y),
                };
                let look = surface.at(place);
                let lift = f64::from(look.height) * HEIGHT_METRES * relief(size);
                let from_centre = radius(size) + lift;
                points.push(direction(size, place).map(|part| part * from_centre));
                looks.push(look);
            }
        }

        let count = (cells as usize + 1).pow(2);
        let mut out = Self {
            middle: direction(
                size,
                Place {
                    face,
                    across: 0,
                    down: 0,
                },
            ),
            points: Vec::with_capacity(count),
            normals: Vec::with_capacity(count),
            places: Vec::with_capacity(count),
            ground: Vec::with_capacity(count),
        };
        let cell_metres = f64::from(half) * TILE_METRES / f64::from(cells);
        for y in 0..=cells {
            for x in 0..=cells {
                let index = (y + 1) as usize * side + (x + 1) as usize;
                let near = [index - 1, index + 1, index - side, index + side];
                let [left, right, up, down] = near.map(|other| points[other]);
                out.points.push(vector(points[index]));
                out.normals
                    .push(vector(unit(cross(minus(down, up), minus(right, left)))));
                let metres = |i| (f64::from(along(i) + half) / 2.0 * TILE_METRES) as f32;
                out.places.push(Vector2::new(metres(x), metres(y)));

                let steepest = near
                    .map(|other| (looks[other].height - looks[index].height).abs())
                    .into_iter()
                    .max()
                    .unwrap_or(0);
                let slope = f64::from(steepest) * HEIGHT_METRES / cell_metres;
                let ground = globe_ground(looks[index].kind, slope);
                out.ground.push(ground as u8);
            }
        }
        out
    }
}

/// The ground that stands for a kind of region, seen from far away.
fn globe_ground(kind: RegionKind, slope: f64) -> Ground {
    match kind {
        // Only molten slag is quite level. The rest of a slag sea is dusty crust.
        RegionKind::SlagSea if slope == 0.0 => Ground::MoltenSlag,
        _ if slope >= GLOBE_ROCK_SLOPE => Ground::Rock,
        RegionKind::GlassDesert => Ground::Glass,
        RegionKind::FungusForest => Ground::Fungus,
        RegionKind::PolarIce => Ground::Ice,
        RegionKind::Megastructure => Ground::Ruin,
        RegionKind::SlagSea | RegionKind::Canyon | RegionKind::Caves => Ground::Dust,
    }
}

/// The land of one region and the scenery around it, both flat and wrapped on the globe. Points
/// are the middles of tiles.
struct RegionMesh {
    /// Tiles of scenery on each side.
    margin: usize,
    /// Metres on the region's map, from its upper left corner.
    flat: Vec<Vector3>,
    /// For the flat shape.
    normals: Vec<Vector3>,
    /// The same points on the globe, as seen from the region's corner.
    round: Vec<f32>,
    ground: Vec<u8>,
    index: usize,
    landing_site: Vector3,
    relief: f64,
    /// From the region's corner, down to the planet's centre.
    centre: Vector3,
}

impl RegionMesh {
    /// As far as a face's grid can be continued.
    fn margin(size: PlanetSize) -> usize {
        match size {
            PlanetSize::Tiny => REGION_SIZE / 4,
            PlanetSize::Small => REGION_SIZE / 2,
            PlanetSize::Medium | PlanetSize::Large => REGION_SIZE,
        }
    }

    fn new(planet: &Planet, at: RegionId) -> Self {
        let size = planet.size();
        let margin = Self::margin(size);
        let side = REGION_SIZE + 2 * margin;
        let first = -(margin as i32);
        let radius = radius(size);
        let relief = relief(size);
        let axes = frame(size, at);
        let half = f64::from(REGION_TILES) * TILE_METRES / 2.0;

        let own = known(planet.region(at));
        let around: Vec<_> = (0..side * side)
            .map(|index| {
                let x = first + (index % side) as i32;
                let y = first + (index / side) as i32;
                (x, y, direction(size, known(size.tile_centre(at, x, y))))
            })
            .collect();
        let inside =
            |x: i32, y: i32| (0..REGION_TILES).contains(&x) && (0..REGION_TILES).contains(&y);

        // The real tiles under the scenery belong to several regions.
        let real: Vec<_> = around
            .iter()
            .map(|&(_, _, towards)| tile_towards(size, towards))
            .collect();
        let mut wanted: Vec<_> = real.iter().map(|&(region, _)| region).collect();
        wanted.sort_unstable();
        wanted.dedup();
        let lands: Vec<_> = thread::scope(|scope| {
            let hands: Vec<_> = wanted
                .iter()
                .map(|&region| scope.spawn(move || planet.region(region)))
                .collect();
            hands
                .into_iter()
                .map(|hand| known(hand.join().ok().flatten()))
                .collect()
        });
        let ground = around
            .iter()
            .zip(&real)
            .map(|(&(x, y, _), &(region, tile))| {
                if inside(x, y) {
                    return own.ground()[(y * REGION_TILES + x) as usize] as u8;
                }
                let land = wanted.binary_search(&region).expect("the region was made");
                lands[land].ground()[tile.y * REGION_SIZE + tile.x] as u8
            })
            .collect();

        let surface = planet.surface();
        let heights: Vec<f64> = around
            .iter()
            .map(|&(x, y, _)| {
                let height = if inside(x, y) {
                    i32::from(own.heights()[(y * REGION_TILES + x) as usize])
                } else {
                    surface.at(known(size.tile_centre(at, x, y))).height
                };
                f64::from(height) * HEIGHT_METRES
            })
            .collect();

        let mut out = Self {
            margin,
            flat: Vec::with_capacity(side * side),
            normals: Vec::with_capacity(side * side),
            round: Vec::with_capacity(side * side * 3),
            ground,
            index: known(size.index(at)),
            landing_site: Vector3::ZERO,
            relief,
            centre: vector([half, -radius, half]),
        };
        let metres = |tile: i32| (f64::from(tile) + 0.5) * TILE_METRES;
        for (index, &(x, y, towards)) in around.iter().enumerate() {
            let height = heights[index];
            out.flat.push(vector([metres(x), height, metres(y)]));

            let (column, row) = (index % side, index / side);
            let (left, right) = (column.max(1) - 1, (column + 1).min(side - 1));
            let (up, down) = (row.max(1) - 1, (row + 1).min(side - 1));
            let rise = |low: usize, high: usize, steps: usize| {
                (heights[high] - heights[low]) / (steps as f64 * TILE_METRES)
            };
            out.normals.push(vector(unit([
                -rise(row * side + left, row * side + right, right - left),
                1.0,
                -rise(up * side + column, down * side + column, down - up),
            ])));

            let from_centre = towards.map(|part| part * (radius + height * relief));
            let local = axes.map(|axis| dot(axis, from_centre));
            let corner = [local[0] + half, local[1] - radius, local[2] + half];
            out.round.extend(corner.map(|part| part as f32));
        }
        let site = own.landing_site();
        out.landing_site = out.flat[(site.y + margin) * side + site.x + margin];
        out
    }

    fn into_dictionary(self) -> VarDictionary {
        let side = REGION_SIZE + 2 * self.margin;
        let mut out = typed("region");
        out.set("index", self.index as i64);
        out.set("side", side as i64);
        out.set("margin", self.margin as i64);
        out.set("tile_metres", TILE_METRES);
        out.set("landing_site", self.landing_site);
        out.set("relief", self.relief);
        out.set("centre", self.centre);
        out.set("flat", &PackedVector3Array::from(self.flat));
        out.set("normals", &PackedVector3Array::from(self.normals));
        out.set("round", &PackedFloat32Array::from(self.round));
        out.set("ground", &PackedByteArray::from(self.ground));
        out.set("indices", &PackedInt32Array::from(grid_indices(side)));
        out
    }
}
