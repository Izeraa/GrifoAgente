// MuseCpp — GGUF interpreter in Rust.
// Step 1: read a GGUF and show what is inside.

use std::fs::File;
use std::io::{self, Read};

/// Variables to run llama.cpp / llamafile, declared in Rust.
/// Same choices the llamafile flags offer, as named fields.
#[derive(Debug, Clone)]
pub struct LlamaConfig {
    pub model_path: String,
    pub context_size: u32,      // -c / --ctx-size
    pub threads: u32,           // -t / --threads
    pub gpu_layers: u32,        // -ngl / --n-gpu-layers
    pub temperature: f32,       // --temp
    pub top_p: f32,             // --top-p
    pub top_k: u32,             // --top-k
    pub repeat_penalty: f32,    // --repeat-penalty
    pub max_tokens: u32,        // -n / --n-predict
    pub batch_size: u32,        // -b / --batch-size
    pub port: u16,              // --port (server)
    pub host: String,           // --host (server)
}

impl Default for LlamaConfig {
    fn default() -> Self {
        Self {
            model_path: "../Qwen2.5-0.5B-Instruct-Q4_K_M.gguf".to_string(),
            context_size: 4096,
            threads: 4,
            gpu_layers: 0,
            temperature: 0.7,
            top_p: 0.9,
            top_k: 40,
            repeat_penalty: 1.1,
            max_tokens: 512,
            batch_size: 512,
            port: 8080,
            host: "127.0.0.1".to_string(),
        }
    }
}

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
