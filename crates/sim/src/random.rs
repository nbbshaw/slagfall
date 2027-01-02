//! Seeded randomness (SplitMix64).

pub(crate) struct Random(u64);

impl Random {
    /// Each fall draws from its own sequence, so nothing the player does changes a later
    /// forecast, and everyone who plays the same seed faces the same falls.
    pub(crate) fn for_fall(seed: u64, fall: u32) -> Self {
        let mut mixer = Self(seed);
        let mixed = mixer.next();
        Self(mixed ^ u64::from(fall))
    }

    /// Who is in the crews, and who is named for what happens to them. `key` stays below the top
    /// bit, so none of these is the sequence of a fall.
    pub(crate) fn for_people(seed: u64, key: u64) -> Self {
        let mut mixer = Self(seed);
        let mixed = mixer.next();
        Self(mixed ^ (1 << 63) ^ key)
    }

    /// Which falls have weather. The constant keeps this from repeating what the forecast of the
    /// same fall rolls.
    pub(crate) fn for_weather(seed: u64, fall: u32) -> Self {
        Self::for_fall(seed ^ 0x7765_6174_6865_7221, fall)
    }

    /// Where the hive's watcher sits before each fall.
    pub(crate) fn for_hive(seed: u64, fall: u32) -> Self {
        Self::for_fall(seed ^ 0x6869_7665_2077_6174, fall)
    }

    /// Where waves come from. The constant does the same here.
    pub(crate) fn for_waves(seed: u64, fall: u32) -> Self {
        Self::for_fall(seed ^ 0x656e_656d_7920_7721, fall)
    }

    /// What kinds of enemies come with the wave of a fall, and for fall 0, in which order they are
    /// met. The constant does the same here.
    pub(crate) fn for_kinds(seed: u64, fall: u32) -> Self {
        Self::for_fall(seed ^ 0x6b69_6e64_7320_2121, fall)
    }

    /// Which way the wind of a gale blows, and how far it carries slag.
    pub(crate) fn for_wind(seed: u64, fall: u32) -> Self {
        Self::for_fall(seed ^ 0x6761_6c65_2077_696e, fall)
    }

    /// Where a zone lies in the rough area that shows first. Each has its own, so that one never
    /// tells of another.
    pub(crate) fn for_rough_area(seed: u64, fall: u32, zone: u32) -> Self {
        let mut mixer = Self::for_fall(seed ^ 0x726f_7567_6861_7265, fall);
        let mixed = mixer.next();
        Self(mixed ^ u64::from(zone))
    }

    /// How long the run is. The constant keeps this from repeating what another feature rolls.
    pub(crate) fn for_length(seed: u64) -> Self {
        Self::for_fall(seed ^ 0x6c65_6e67_7468_2121, 0)
    }

    /// Which trainings are on the card of a calm. The constant does the same here.
    pub(crate) fn for_trainings(seed: u64, fall: u32) -> Self {
        Self::for_fall(seed ^ 0x7472_6169_6e69_6e67, fall)
    }

    /// Where the property of the last outpost lies.
    pub(crate) fn for_lost_property(seed: u64) -> Self {
        Self::for_fall(seed ^ 0x6c6f_7374_2070_726f, 0)
    }

    /// Where a fall uncovers old metal.
    pub(crate) fn for_uncovered_metal(seed: u64, fall: u32) -> Self {
        Self::for_fall(seed ^ 0x6f6c_645f_6d65_7461, fall)
    }

    /// Which vent each fall opens, and for fall 0, where all of them are.
    pub(crate) fn for_vents(seed: u64, fall: u32) -> Self {
        Self::for_fall(seed ^ 0x736c_6167_2076_656e, fall)
    }

    /// Which upgrades the player can pick from after the run on this seed. `picked` is how many
    /// they have already, so that the same seed can offer others the next time.
    pub(crate) fn for_pick(seed: u64, picked: u32) -> Self {
        Self::for_fall(seed ^ 0x7069_636b_2061_6761, picked)
    }

    /// Which trainings of the run on this seed are passed on first.
    pub(crate) fn for_handover(seed: u64) -> Self {
        Self::for_fall(seed ^ 0x6861_6e64_6f76_6572, 0)
    }

    /// Who of the run on this seed comes back in the next.
    pub(crate) fn for_familiar_face(seed: u64) -> Self {
        Self::for_fall(seed ^ 0x6661_6d69_6c69_6172, 0)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number from 0 up to, but not including, `limit`.
    pub(crate) fn below(&mut self, limit: u32) -> u32 {
        (((self.next() >> 32) * u64::from(limit)) >> 32) as u32
    }

    pub(crate) fn shuffle<T>(&mut self, list: &mut [T]) {
        for last in (1..list.len()).rev() {
            list.swap(last, self.below(last as u32 + 1) as usize);
        }
    }

    /// A number from `low` to `high`, both included.
    pub(crate) fn between(&mut self, low: i32, high: i32) -> i32 {
        low + self.below((high - low + 1) as u32) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::Random;

    #[test]
    fn matches_the_published_splitmix64_sequence() {
        let mut random = Random(1_234_567);
        assert_eq!(random.next(), 6_457_827_717_110_365_317);
        assert_eq!(random.next(), 3_203_168_211_198_807_973);
    }

    #[test]
    fn stays_in_range_and_reaches_both_ends() {
        let mut random = Random::for_fall(7, 1);
        let rolls: Vec<i32> = (0..1000).map(|_| random.between(-2, 2)).collect();
        assert_eq!(rolls.iter().min(), Some(&-2));
        assert_eq!(rolls.iter().max(), Some(&2));
    }
}
