// MuseCpp — GGUF interpreter in Rust.
// Step 1: read a GGUF and show what is inside.

use std::fs::File;
use std::io::{self, Read};

pub struct GgufHeader {
    pub version: u32,
    pub tensor_count: u64,
    pub metadata_count: u64,
}

fn read_u32(file: &mut File) -> io::Result<u32> {
    let mut buf = [0u8; 4];
    file.read_exact(&mut buf)?;
    Ok(u32::from_le_bytes(buf))
}

fn read_u64(file: &mut File) -> io::Result<u64> {
    let mut buf = [0u8; 8];
    file.read_exact(&mut buf)?;
    Ok(u64::from_le_bytes(buf))
}

pub fn read_header(path: &str) -> io::Result<GgufHeader> {
    let mut file = File::open(path)?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)?;
    if &magic != b"GGUF" {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not a GGUF file"));
    }
    Ok(GgufHeader {
        version: read_u32(&mut file)?,
        tensor_count: read_u64(&mut file)?,
        metadata_count: read_u64(&mut file)?,
    })
}
