//! What the tests of packs share.

// As in src/engines.rs; and not every test uses all of it.
#![allow(clippy::disallowed_methods, dead_code)]

use sha2::{Digest, Sha256};
use std::path::Path;

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The start of a library for a processor (183: arm64, 62: x86-64), and `rest`.
pub fn library(machine: u16, rest: &str) -> Vec<u8> {
    let mut library = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x03\0".to_vec();
    library.extend(machine.to_le_bytes());
    library.extend(rest.as_bytes());
    library
}

/// A zip of stored files.
pub fn zip(path: &Path, files: &[(&str, &[u8])]) {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let at = out.len() as u32;
        let size = (data.len() as u32).to_le_bytes();
        // Version, flags, method, time, date, CRC, the sizes, the name's length, no extra field.
        let mut common = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        for part in [&crc32fast::hash(data).to_le_bytes(), &size, &size] {
            common.extend(part);
        }
        common.extend((name.len() as u16).to_le_bytes());
        common.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(*data);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&common);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let (at, count) = (out.len() as u32, (files.len() as u16).to_le_bytes());
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([count, count].concat());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    std::fs::write(path, out).unwrap();
}
