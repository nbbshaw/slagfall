//! A fingerprint of the whole simulation, for comparing two devices.

use std::io::{self, Write};

use serde::Serialize;

/// 64-bit FNV-1a over the JSON form of a value. Hashing the serialised form means a new
/// field is always covered, and byte order and struct padding cannot affect the result.
struct Fnv(u64);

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

pub(crate) fn checksum(value: &impl Serialize) -> u64 {
    let mut hash = Fnv(0xcbf2_9ce4_8422_2325);
    serde_json::to_writer(&mut hash, value).expect("simulation state always serialises");
    hash.0
}
