//! The numbers in `game/data/chains.json`.

use serde::{Deserialize, Serialize};
use slagfall_planet::{Region, SiteKind};

use crate::UNITS_PER_TILE;
use crate::buildings::{BuildingKind, BuildingRules};
use crate::rules::{MOST, if_on, in_range};

/// The sites that hold raw goods of this name. Metal and machines are not goods.
fn site_kind(goods: &str) -> Option<SiteKind> {
    match goods {
        "ice" => Some(SiteKind::Ice),
        "sulphur" => Some(SiteKind::Sulphur),
        "copper" => Some(SiteKind::Copper),
        "sand" => Some(SiteKind::Sand),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChainRules {
    /// Every kind of goods, by the name that orders and the snapshot use. Each is made only from
    /// goods before it in this list, so nothing can go round in a circle.
    pub goods: Vec<String>,
    /// What lies in the ground at the start. With `in_land`, a run fills this in from its land
    /// as it starts, and nothing else that stands here counts.
    pub deposits: Vec<DepositRules>,
    /// The goods that lie where the land itself has them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub in_land: Vec<LandGoods>,
    /// The goods that the landing pad keeps.
    pub pad: PadStore,
    pub belts: BeltRules,
    /// Drills and workshops. The player can build them like the kinds in `buildings.json`.
    pub kinds: Vec<WorkKind>,
    /// A lower price for the first ones of a run. `None` while it is off.
    #[serde(
        default,
        deserialize_with = "if_on",
        skip_serializing_if = "Option::is_none"
    )]
    pub first_price: Option<FirstPrice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FirstPrice {
    /// In place of the usual metal.
    pub metal: u32,
    /// The names of the kinds, each of which has this price once in a run.
    pub kinds: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepositRules {
    pub goods: String,
    pub holds: u32,
    /// Counted from the landing pad.
    pub x: i32,
    pub y: i32,
}

/// Goods that a run finds at every site of the land with the same name. Land without such a site
/// has none of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandGoods {
    /// `ice`, `sulphur`, `copper` or `sand`.
    pub goods: String,
    /// What an ordinary site holds. A rich one holds more.
    pub holds: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PadStore {
    pub goods: Vec<String>,
    /// Of each.
    pub holds: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeltRules {
    pub tiles_per_metal: u32,
    pub tiles_laid_per_second: u32,
    pub goods_a_minute: u32,
    /// For one cut.
    pub mend_metal: u32,
    pub mend_seconds: u32,
    /// How near slag must land to cut a belt.
    pub cut_radius_per_size: i32,
    /// Whether belts can be ordered in the salvage, to wait for the calm, and whether one between
    /// the same ends moves the old one in place of lying beside it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wait_and_move: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkKind {
    pub building: BuildingKind,
    pub work: Work,
}

/// What a building does with goods.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Work {
    /// What one batch uses. A building that takes nothing is a drill, and must stand on a
    /// deposit of what it makes.
    pub takes: Vec<Batch>,
    pub makes: Batch,
    pub batch_seconds: u32,
    /// How much of each kind of goods fits inside.
    pub holds: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub goods: String,
    pub count: u32,
}

impl Work {
    pub(crate) fn is_drill(&self) -> bool {
        self.takes.is_empty()
    }
}

impl ChainRules {
    pub(crate) fn check(&self, buildings: Option<&BuildingRules>) -> Result<(), String> {
        let buildings = buildings.ok_or("buildings.json must be on too")?;
        in_range("the number of goods", self.goods.len(), 1, 100)?;
        for (index, name) in self.goods.iter().enumerate() {
            let plain = |letter: char| letter.is_ascii_lowercase() || letter == '_';
            if name.is_empty() || !name.chars().all(plain) {
                return Err("the name of goods must be small letters and _".into());
            }
            if self.goods[..index].contains(name) {
                return Err(format!("the goods {name} are given twice"));
            }
        }
        in_range("the number of deposits", self.deposits.len(), 0, 100)?;
        for deposit in &self.deposits {
            self.place_of(&deposit.goods)?;
            in_range("holds of a deposit", deposit.holds, 1, MOST)?;
            for offset in [deposit.x, deposit.y] {
                in_range("the place of a deposit", offset, -20_000, 20_000)?;
            }
        }
        for (index, land) in self.in_land.iter().enumerate() {
            let name = &land.goods;
            self.place_of(name)?;
            if site_kind(name).is_none() {
                return Err(format!("no land has sites of {name}"));
            }
            if self.in_land[..index].iter().any(|all| all.goods == *name) {
                return Err(format!("in_land has {name} twice"));
            }
            in_range("holds in in_land", land.holds, 1, MOST)?;
        }
        in_range(
            "the number of goods at the pad",
            self.pad.goods.len(),
            1,
            100,
        )?;
        for (index, name) in self.pad.goods.iter().enumerate() {
            self.place_of(name)?;
            if self.pad.goods[..index].contains(name) {
                return Err(format!("the pad keeps {name} twice"));
            }
        }
        in_range("holds of the pad", self.pad.holds, 1, MOST)?;
        self.belts.check()?;
        in_range("the number of kinds", self.kinds.len(), 0, 100)?;
        for (index, kind) in self.kinds.iter().enumerate() {
            let name = &kind.building.name;
            let named = |why: String| format!("{name}: {why}");
            kind.building.check().map_err(named)?;
            self.check_work(&kind.work).map_err(named)?;
            let before = self.kinds[..index].iter().map(|kind| &kind.building);
            if buildings
                .kinds
                .iter()
                .chain(before)
                .any(|other| other.name == *name)
            {
                return Err(format!("the kind {name} is given twice"));
            }
            if kind.work.is_drill() {
                self.check_drill(kind).map_err(named)?;
            }
        }
        self.check_first_price()
    }

    fn check_first_price(&self) -> Result<(), String> {
        let Some(FirstPrice { metal, kinds }) = &self.first_price else {
            return Ok(());
        };
        for (index, name) in kinds.iter().enumerate() {
            let mut all = self.kinds.iter().map(|kind| &kind.building);
            let kind = all.find(|kind| kind.name == *name);
            let kind = kind.ok_or_else(|| format!("first_price: there is no {name} here"))?;
            if kinds[..index].contains(name) {
                return Err(format!("first_price has {name} twice"));
            }
            in_range("metal of first_price", *metal, 1, kind.price.metal)?;
        }
        Ok(())
    }

    /// Puts the deposits where this land has them. Doing it again changes nothing.
    pub(crate) fn dig_into(&mut self, region: &Region, seed: u64) {
        if self.in_land.is_empty() {
            return;
        }
        let pad = region.landing_site();
        let offset = |tile: usize, pad: usize| (tile as i32 - pad as i32) * UNITS_PER_TILE;
        let sites = region.sites(seed);
        let deposits = sites.iter().filter_map(|site| {
            let here = |land: &&LandGoods| site_kind(&land.goods) == Some(site.kind);
            let land = self.in_land.iter().find(here)?;
            Some(DepositRules {
                goods: land.goods.clone(),
                holds: (land.holds * u32::from(site.richness) / 100).clamp(1, MOST),
                x: offset(site.at.x, pad.x),
                y: offset(site.at.y, pad.y),
            })
        });
        self.deposits = deposits.collect();
    }

    /// A drill digs from one deposit, so no second one with its goods may fit under it.
    fn check_drill(&self, kind: &WorkKind) -> Result<(), String> {
        // The land keeps its sites only so far apart.
        if !self.in_land.is_empty() && kind.building.width.max(kind.building.depth) > 3 {
            return Err("a drill for in_land is at most 3 tiles wide and deep".into());
        }
        let (width, depth) = (
            kind.building.width * UNITS_PER_TILE,
            kind.building.depth * UNITS_PER_TILE,
        );
        let of_its_goods = |deposit: &&DepositRules| deposit.goods == kind.work.makes.goods;
        let deposits: Vec<_> = self.deposits.iter().filter(of_its_goods).collect();
        for (index, a) in deposits.iter().enumerate() {
            let is_near =
                |b: &&DepositRules| (a.x - b.x).abs() < width && (a.y - b.y).abs() < depth;
            if deposits[..index].iter().any(is_near) {
                return Err("two deposits of its goods fit under it".into());
            }
        }
        Ok(())
    }

    /// Whether the pad could ever hold what something costs.
    pub(crate) fn check_price_at_pad(
        &self,
        what: &str,
        goods: &String,
        count: u32,
    ) -> Result<(), String> {
        if !self.pad.goods.contains(goods) {
            return Err(format!("{what}: the pad does not keep {goods}"));
        }
        in_range(&format!("the count of {what}"), count, 1, self.pad.holds)
    }

    /// The place of these goods in the list.
    fn place_of(&self, name: &str) -> Result<usize, String> {
        let found = self.goods.iter().position(|other| other == name);
        found.ok_or_else(|| format!("there are no goods called {name}"))
    }

    fn check_work(&self, work: &Work) -> Result<(), String> {
        let made = self.place_of(&work.makes.goods)?;
        in_range("holds", work.holds, 1, MOST)?;
        in_range("batch_seconds", work.batch_seconds, 1, 3600)?;
        in_range("makes", work.makes.count, 1, work.holds)?;
        for (index, taken) in work.takes.iter().enumerate() {
            in_range("takes", taken.count, 1, work.holds)?;
            if self.place_of(&taken.goods)? >= made {
                let (taken, made) = (&taken.goods, &work.makes.goods);
                return Err(format!(
                    "{taken} must come before {made} in the list of goods"
                ));
            }
            if work.takes[..index]
                .iter()
                .any(|other| other.goods == taken.goods)
            {
                return Err(format!("{} is taken twice", taken.goods));
            }
        }
        // Half a batch would be left in the ground for ever.
        in_range(
            "what a drill makes",
            work.makes.count,
            1,
            if work.is_drill() { 1 } else { MOST },
        )
    }
}

impl BeltRules {
    fn check(&self) -> Result<(), String> {
        in_range("tiles_per_metal", self.tiles_per_metal, 1, MOST)?;
        in_range("tiles_laid_per_second", self.tiles_laid_per_second, 1, MOST)?;
        in_range("goods_a_minute", self.goods_a_minute, 1, MOST)?;
        in_range("mend_metal", self.mend_metal, 0, MOST)?;
        in_range("mend_seconds", self.mend_seconds, 1, 3600)?;
        in_range("cut_radius_per_size", self.cut_radius_per_size, 0, 10_000)
    }
}
