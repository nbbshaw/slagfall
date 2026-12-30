//! A fingerprint of the whole simulation, for comparing two devices.

use std::io::{self, Write};

use serde::Serialize;

/// 64-bit FNV-1a over the JSON form of a value. Hashing the serialised form means a new
/// field is always covered, and byte order and struct padding cannot affect the result.
pub(crate) struct Fnv(u64);

impl Write for Fnv {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Fnv {
    pub(crate) fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    pub(crate) fn add_text(&mut self, text: &str) {
        self.write_all(text.as_bytes())
            .expect("hashing never fails");
    }

    pub(crate) fn add(&mut self, value: &impl Serialize) {
        serde_json::to_writer(self, value).expect("simulation state always serialises");
    }

    pub(crate) fn finish(&self) -> u64 {
        self.0
    }
}

pub(crate) fn checksum(value: &impl Serialize) -> u64 {
    let mut hash = Fnv::new();
    hash.add(value);
    hash.finish()
}
