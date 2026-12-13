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

/// Every llama.cpp flag as a named variable. If llama.cpp
/// delivers how it must run, great; to adapt a GGUF ourselves,
/// having each one declared is what matters.
#[derive(Debug, Clone)]
pub struct LlamaFlags {
    pub model: String,            // -m / --model
    pub prompt: String,           // -p / --prompt
    pub file: String,             // -f / --file
    pub interactive: bool,        // -i / --interactive
    pub instruct: bool,           // --instruct
    pub chat_template: String,    // --chat-template
    pub system_prompt: String,    // -sys / --system-prompt
    pub seed: i64,                // -s / --seed
    pub ctx_size: u32,            // -c / --ctx-size
    pub n_predict: i32,           // -n / --n-predict
    pub batch_size: u32,          // -b / --batch-size
    pub ubatch_size: u32,         // -ub / --ubatch-size
    pub threads: u32,             // -t / --threads
    pub threads_batch: u32,       // -tb / --threads-batch
    pub n_gpu_layers: u32,        // -ngl / --n-gpu-layers
    pub main_gpu: u32,            // -mg / --main-gpu
    pub tensor_split: String,     // -ts / --tensor-split
    pub split_mode: String,       // -sm / --split-mode
    pub mmap: bool,               // --mmap / --no-mmap
    pub mlock: bool,              // --mlock
    pub flash_attn: bool,         // -fa / --flash-attn
    pub cache_type_k: String,     // -ctk / --cache-type-k
    pub cache_type_v: String,     // -ctv / --cache-type-v
    pub rope_freq_base: f32,      // --rope-freq-base
    pub rope_freq_scale: f32,     // --rope-freq-scale
    pub yarn_ext_factor: f32,     // --yarn-ext-factor
    pub temp: f32,                // --temp
    pub top_k: u32,               // --top-k
    pub top_p: f32,               // --top-p
    pub min_p: f32,               // --min-p
    pub typical_p: f32,           // --typical
    pub repeat_last_n: u32,       // --repeat-last-n
    pub repeat_penalty: f32,      // --repeat-penalty
    pub presence_penalty: f32,    // --presence-penalty
    pub frequency_penalty: f32,   // --frequency-penalty
    pub mirostat: u32,            // --mirostat
    pub mirostat_lr: f32,         // --mirostat-lr
    pub mirostat_ent: f32,        // --mirostat-ent
    pub grammar: String,          // --grammar
    pub json_schema: String,      // -j / --json-schema
    pub logit_bias: String,       // -l / --logit-bias
    pub host: String,             // --host
    pub port: u16,                // --port
    pub api_key: String,          // --api-key
    pub parallel: u32,            // -np / --parallel
    pub cont_batching: bool,      // -cb / --cont-batching
    pub embedding: bool,          // --embedding
    pub pooling: String,          // --pooling
    pub verbose: bool,            // -v / --verbose
    pub log_disable: bool,        // --log-disable
}

impl Default for LlamaFlags {
    fn default() -> Self {
        Self {
            model: "../Qwen2.5-0.5B-Instruct-Q4_K_M.gguf".to_string(),
            prompt: String::new(),
            file: String::new(),
            interactive: false,
            instruct: true,
            chat_template: String::new(),
            system_prompt: String::new(),
            seed: -1,
            ctx_size: 4096,
            n_predict: -1,
            batch_size: 512,
            ubatch_size: 512,
            threads: 4,
            threads_batch: 4,
            n_gpu_layers: 0,
            main_gpu: 0,
            tensor_split: String::new(),
            split_mode: "layer".to_string(),
            mmap: true,
            mlock: false,
            flash_attn: false,
            cache_type_k: "f16".to_string(),
            cache_type_v: "f16".to_string(),
            rope_freq_base: 0.0,
            rope_freq_scale: 0.0,
            yarn_ext_factor: -1.0,
            temp: 0.7,
            top_k: 40,
            top_p: 0.9,
            min_p: 0.05,
            typical_p: 1.0,
            repeat_last_n: 64,
            repeat_penalty: 1.1,
            presence_penalty: 0.0,
            frequency_penalty: 0.0,
            mirostat: 0,
            mirostat_lr: 0.1,
            mirostat_ent: 5.0,
            grammar: String::new(),
            json_schema: String::new(),
            logit_bias: String::new(),
            host: "127.0.0.1".to_string(),
            port: 8080,
            api_key: String::new(),
            parallel: 1,
            cont_batching: false,
            embedding: false,
            pooling: String::new(),
            verbose: false,
            log_disable: false,
        }
    }
}

/// Dequantize one Q8_0 block: f16 scale + 32 int8 values.
/// value = scale * quantized. The first real math of MuseCpp.
pub fn dequantize_q8_0(block: &[u8]) -> [f32; 32] {
    let scale = f16_to_f32(u16::from_le_bytes([block[0], block[1]]));
    let mut out = [0.0f32; 32];
    for i in 0..32 {
        out[i] = scale * (block[2 + i] as i8) as f32;
    }
    out
}

pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) & 1) as u32;
    let exp = ((bits >> 10) & 0x1f) as i32;
    let frac = (bits & 0x3ff) as u32;
    if exp == 0 {
        return if frac == 0 { 0.0 } else {
            let v = (frac as f32) / 1024.0 * (2.0f32).powi(-14);
            if sign == 1 { -v } else { v }
        };
    }
    if exp == 31 {
        return if frac == 0 { f32::INFINITY } else { f32::NAN };
    }
    let v = (1.0 + (frac as f32) / 1024.0) * (2.0f32).powi(exp - 15);
    if sign == 1 { -v } else { v }
}

/// Dot product: the heart of every layer.
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

/// One tensor of the model, as declared in the GGUF.
#[derive(Debug, Clone)]
pub struct TensorInfo {
    pub name: String,
    pub shape: Vec<u64>,
    pub kind: u32,
    pub offset: u64,
}

fn read_string(file: &mut File) -> io::Result<String> {
    let len = read_u64(file)? as usize;
    let mut buf = vec![0u8; len];
    file.read_exact(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).to_string())
}

fn skip_value(file: &mut File, kind: u32) -> io::Result<()> {
    match kind {
        0 | 1 | 7 => { file.read_exact(&mut [0u8; 1])?; }
        2 | 3 => { file.read_exact(&mut [0u8; 2])?; }
        4 | 5 | 6 => { file.read_exact(&mut [0u8; 4])?; }
        8 => { read_string(file)?; }
        9 => {
            let elem = read_u32(file)?;
            let count = read_u64(file)?;
            for _ in 0..count { skip_value(file, elem)?; }
        }
        10 | 11 | 12 => { file.read_exact(&mut [0u8; 8])?; }
        _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "unknown metadata type")),
    }
    Ok(())
}

/// Read header, skip metadata, list every tensor by name.
pub fn list_tensors(path: &str) -> io::Result<Vec<TensorInfo>> {
    let mut file = File::open(path)?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)?;
    if &magic != b"GGUF" {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not a GGUF file"));
    }
    let _version = read_u32(&mut file)?;
    let tensor_count = read_u64(&mut file)?;
    let metadata_count = read_u64(&mut file)?;
    for _ in 0..metadata_count {
        let _key = read_string(&mut file)?;
        let kind = read_u32(&mut file)?;
        skip_value(&mut file, kind)?;
    }
    let mut tensors = Vec::new();
    for _ in 0..tensor_count {
        let name = read_string(&mut file)?;
        let dims = read_u32(&mut file)?;
        let mut shape = Vec::new();
        for _ in 0..dims { shape.push(read_u64(&mut file)?); }
        let kind = read_u32(&mut file)?;
        let offset = read_u64(&mut file)?;
        tensors.push(TensorInfo { name, shape, kind, offset });
    }
    Ok(tensors)
}

use std::io::{Seek, SeekFrom};

/// Where the tensor data starts: after header, metadata and
/// tensor list, aligned to 32 bytes.
pub fn data_start(path: &str) -> io::Result<u64> {
    let mut file = File::open(path)?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)?;
    let _version = read_u32(&mut file)?;
    let tensor_count = read_u64(&mut file)?;
    let metadata_count = read_u64(&mut file)?;
    for _ in 0..metadata_count {
        let _key = read_string(&mut file)?;
        let kind = read_u32(&mut file)?;
        skip_value(&mut file, kind)?;
    }
    for _ in 0..tensor_count {
        let _name = read_string(&mut file)?;
        let dims = read_u32(&mut file)?;
        for _ in 0..dims { read_u64(&mut file)?; }
        read_u32(&mut file)?;
        read_u64(&mut file)?;
    }
    let pos = file.stream_position()?;
    Ok((pos + 31) / 32 * 32)
}

/// Read raw bytes of one tensor and dequantize its first
/// Q8_0 block for real.
pub fn first_block_values(path: &str, tensor: &TensorInfo) -> io::Result<[f32; 32]> {
    let start = data_start(path)?;
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(start + tensor.offset))?;
    let mut block = [0u8; 34];
    file.read_exact(&mut block)?;
    Ok(dequantize_q8_0(&block))
}

/// RMSNorm: normalize the vector, scale by the learned weight.
pub fn rms_norm(x: &[f32], weight: &[f32], eps: f32) -> Vec<f32> {
    let mean_sq = x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
    let inv = 1.0 / (mean_sq + eps).sqrt();
    x.iter().zip(weight.iter()).map(|(v, w)| v * inv * w).collect()
}

/// SiLU activation, used in the feed-forward gate.
pub fn silu(x: f32) -> f32 {
    x / (1.0 + (-x).exp())
}

/// Softmax over attention scores.
pub fn softmax(x: &mut [f32]) {
    let max = x.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let mut sum = 0.0;
    for v in x.iter_mut() {
        *v = (*v - max).exp();
        sum += *v;
    }
    for v in x.iter_mut() { *v /= sum; }
}

/// Matrix times vector: out[i] = dot(row i, x).
pub fn matvec(matrix: &[Vec<f32>], x: &[f32]) -> Vec<f32> {
    matrix.iter().map(|row| dot(row, x)).collect()
}

/// Feed-forward: down(silu(gate(x)) * up(x)).
pub fn feed_forward(x: &[f32], gate: &[Vec<f32>], up: &[Vec<f32>], down: &[Vec<f32>]) -> Vec<f32> {
    let g = matvec(gate, x);
    let u = matvec(up, x);
    let hidden: Vec<f32> = g.iter().zip(u.iter()).map(|(a, b)| silu(*a) * b).collect();
    matvec(down, &hidden)
}

/// RoPE: rotate pairs of dimensions by position angle.
pub fn rope(x: &mut [f32], position: usize, freq_base: f32) {
    let dim = x.len();
    for i in (0..dim).step_by(2) {
        let freq = 1.0 / freq_base.powf(i as f32 / dim as f32);
        let angle = position as f32 * freq;
        let (sin, cos) = angle.sin_cos();
        let a = x[i];
        let b = x[i + 1];
        x[i] = a * cos - b * sin;
        x[i + 1] = a * sin + b * cos;
    }
}

/// KV cache: keys and values of every past position, per layer.
#[derive(Debug, Default)]
pub struct KvCache {
    pub keys: Vec<Vec<f32>>,
    pub values: Vec<Vec<f32>>,
}

/// One attention head: score against the cache, softmax, mix values.
pub fn attention_head(query: &[f32], cache: &KvCache) -> Vec<f32> {
    let scale = 1.0 / (query.len() as f32).sqrt();
    let mut scores: Vec<f32> = cache.keys.iter()
        .map(|k| dot(query, k) * scale)
        .collect();
    softmax(&mut scores);
    let dim = query.len();
    let mut out = vec![0.0f32; dim];
    for (score, value) in scores.iter().zip(cache.values.iter()) {
        for i in 0..dim { out[i] += score * value[i]; }
    }
    out
}

/// Model shape, read from the GGUF metadata.
#[derive(Debug, Clone)]
pub struct ModelConfig {
    pub block_count: usize,        // qwen2.block_count = 24
    pub embedding_length: usize,   // 896
    pub feed_forward_length: usize,// 4864
    pub head_count: usize,         // 14
    pub head_count_kv: usize,      // 2
    pub context_length: usize,     // 32768
    pub vocab_size: usize,         // 151936
    pub rope_freq_base: f32,       // 1000000.0
    pub rms_eps: f32,
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            block_count: 24,
            embedding_length: 896,
            feed_forward_length: 4864,
            head_count: 14,
            head_count_kv: 2,
            context_length: 32768,
            vocab_size: 151936,
            rope_freq_base: 1_000_000.0,
            rms_eps: 1e-6,
        }
    }
}

/// Greedy sampling: the most likely next token.
pub fn sample_greedy(logits: &[f32]) -> usize {
    logits.iter().enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
        .map(|(i, _)| i)
        .unwrap_or(0)
}

/// Temperature + top-p sampling, with a simple seeded RNG.
pub fn sample_top_p(logits: &[f32], temperature: f32, top_p: f32, seed: &mut u64) -> usize {
    let mut probs: Vec<f32> = logits.iter().map(|v| v / temperature.max(0.01)).collect();
    softmax(&mut probs);
    let mut indexed: Vec<(usize, f32)> = probs.into_iter().enumerate().collect();
    indexed.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let mut cumulative = 0.0;
    let mut kept = Vec::new();
    for (i, p) in indexed {
        cumulative += p;
        kept.push((i, p));
        if cumulative >= top_p { break; }
    }
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    let r = ((*seed >> 33) as f32) / (u32::MAX as f32) * cumulative;
    let mut acc = 0.0;
    for (i, p) in kept {
        acc += p;
        if r <= acc { return i; }
    }
    0
}

/// Weights of one transformer block.
#[derive(Debug, Default)]
pub struct BlockWeights {
    pub attn_norm: Vec<f32>,
    pub attn_q: Vec<Vec<f32>>,
    pub attn_k: Vec<Vec<f32>>,
    pub attn_v: Vec<Vec<f32>>,
    pub attn_output: Vec<Vec<f32>>,
    pub ffn_norm: Vec<f32>,
    pub ffn_gate: Vec<Vec<f32>>,
    pub ffn_up: Vec<Vec<f32>>,
    pub ffn_down: Vec<Vec<f32>>,
}

/// The whole model in memory.
#[derive(Debug, Default)]
pub struct Model {
    pub config: ModelConfig,
    pub token_embedding: Vec<Vec<f32>>,
    pub blocks: Vec<BlockWeights>,
    pub output_norm: Vec<f32>,
}

/// Forward one token through every block. Returns logits.
pub fn forward(model: &Model, token: usize, position: usize, caches: &mut [KvCache]) -> Vec<f32> {
    let cfg = &model.config;
    let head_dim = cfg.embedding_length / cfg.head_count;
    let mut x = model.token_embedding[token].clone();

    for (layer, block) in model.blocks.iter().enumerate() {
        // attention
        let normed = rms_norm(&x, &block.attn_norm, cfg.rms_eps);
        let mut q = matvec(&block.attn_q, &normed);
        let mut k = matvec(&block.attn_k, &normed);
        let v = matvec(&block.attn_v, &normed);
        for head in 0..cfg.head_count {
            rope(&mut q[head * head_dim..(head + 1) * head_dim], position, cfg.rope_freq_base);
        }
        for head in 0..cfg.head_count_kv {
            rope(&mut k[head * head_dim..(head + 1) * head_dim], position, cfg.rope_freq_base);
        }
        caches[layer].keys.push(k);
        caches[layer].values.push(v);
        let mut attn_out = vec![0.0f32; cfg.embedding_length];
        let group = cfg.head_count / cfg.head_count_kv;
        for head in 0..cfg.head_count {
            let kv_head = head / group;
            let query = &q[head * head_dim..(head + 1) * head_dim];
            let head_cache = KvCache {
                keys: caches[layer].keys.iter()
                    .map(|k| k[kv_head * head_dim..(kv_head + 1) * head_dim].to_vec())
                    .collect(),
                values: caches[layer].values.iter()
                    .map(|v| v[kv_head * head_dim..(kv_head + 1) * head_dim].to_vec())
                    .collect(),
            };
            let out = attention_head(query, &head_cache);
            attn_out[head * head_dim..(head + 1) * head_dim].copy_from_slice(&out);
        }
        let projected = matvec(&block.attn_output, &attn_out);
        for i in 0..x.len() { x[i] += projected[i]; }

        // feed-forward
        let normed = rms_norm(&x, &block.ffn_norm, cfg.rms_eps);
        let ffn = feed_forward(&normed, &block.ffn_gate, &block.ffn_up, &block.ffn_down);
        for i in 0..x.len() { x[i] += ffn[i]; }
    }

    let normed = rms_norm(&x, &model.output_norm, cfg.rms_eps);
    // tied embeddings: logits = embedding matrix times normed
    model.token_embedding.iter().map(|row| dot(row, &normed)).collect()
}

/// Tensor kinds we meet in Q4_K_M models.
pub mod kind {
    pub const F32: u32 = 0;
    pub const F16: u32 = 1;
    pub const Q4_0: u32 = 2;
    pub const Q8_0: u32 = 8;
    pub const Q4_K: u32 = 12;
    pub const Q6_K: u32 = 14;
}

/// Dequantize a whole tensor to f32 values.
/// Q8_0 and F32/F16 done; Q4_K/Q6_K next steps of the ladder.
pub fn dequantize_tensor(raw: &[u8], kind: u32, count: usize) -> Vec<f32> {
    match kind {
        kind::F32 => raw.chunks_exact(4).take(count)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect(),
        kind::F16 => raw.chunks_exact(2).take(count)
            .map(|c| f16_to_f32(u16::from_le_bytes([c[0], c[1]]))).collect(),
        kind::Q8_0 => {
            let mut out = Vec::with_capacity(count);
            for block in raw.chunks_exact(34) {
                out.extend_from_slice(&dequantize_q8_0(block));
                if out.len() >= count { break; }
            }
            out.truncate(count);
            out
        }
        kind::Q4_K => {
            let mut out = Vec::with_capacity(count);
            for block in raw.chunks_exact(144) {
                out.extend_from_slice(&dequantize_q4_k(block));
                if out.len() >= count { break; }
            }
            out.truncate(count);
            out
        }
        kind::Q6_K => {
            let mut out = Vec::with_capacity(count);
            for block in raw.chunks_exact(210) {
                out.extend_from_slice(&dequantize_q6_k(block));
                if out.len() >= count { break; }
            }
            out.truncate(count);
            out
        }
        _ => vec![0.0; count],
    }
}

/// Bytes one tensor occupies in the file, by kind.
pub fn tensor_bytes(kind: u32, count: usize) -> usize {
    match kind {
        kind::F32 => count * 4,
        kind::F16 => count * 2,
        kind::Q8_0 => count / 32 * 34,
        kind::Q4_K => count / 256 * 144,
        kind::Q6_K => count / 256 * 210,
        _ => count,
    }
}

/// Dequantize one Q4_K super-block: 256 values in 144 bytes.
/// d, dmin (f16), 12 bytes of packed scales/mins, 128 bytes
/// of 4-bit quants.
pub fn dequantize_q4_k(block: &[u8]) -> [f32; 256] {
    let d = f16_to_f32(u16::from_le_bytes([block[0], block[1]]));
    let dmin = f16_to_f32(u16::from_le_bytes([block[2], block[3]]));
    let scales = &block[4..16];
    let quants = &block[16..144];

    let get_scale_min = |j: usize| -> (u8, u8) {
        if j < 4 {
            (scales[j] & 63, scales[j + 4] & 63)
        } else {
            (
                (scales[j + 4] & 0x0f) | ((scales[j - 4] >> 6) << 4),
                (scales[j + 4] >> 4) | ((scales[j] >> 6) << 4),
            )
        }
    };

    let mut out = [0.0f32; 256];
    for j in 0..8 {
        let (scale, min) = get_scale_min(j);
        let d1 = d * scale as f32;
        let m1 = dmin * min as f32;
        for l in 0..32 {
            let byte = quants[j * 16 + l / 2];
            let q = if l % 2 == 0 { byte & 0x0f } else { byte >> 4 };
            out[j * 32 + l] = d1 * q as f32 - m1;
        }
    }
    out
}

/// Dequantize one Q6_K super-block: 256 values in 210 bytes.
pub fn dequantize_q6_k(block: &[u8]) -> [f32; 256] {
    let ql = &block[0..128];
    let qh = &block[128..192];
    let scales = &block[192..208];
    let d = f16_to_f32(u16::from_le_bytes([block[208], block[209]]));
    let mut out = [0.0f32; 256];
    for n in 0..2 {
        for l in 0..32 {
            let is = l / 16;
            let q1 = ((ql[n * 64 + l] & 0x0f) | ((qh[n * 32 + l] & 3) << 4)) as i32 - 32;
            let q2 = ((ql[n * 64 + l + 32] & 0x0f) | (((qh[n * 32 + l] >> 2) & 3) << 4)) as i32 - 32;
            let q3 = ((ql[n * 64 + l] >> 4) | (((qh[n * 32 + l] >> 4) & 3) << 4)) as i32 - 32;
            let q4 = ((ql[n * 64 + l + 32] >> 4) | (((qh[n * 32 + l] >> 6) & 3) << 4)) as i32 - 32;
            out[n * 128 + l] = d * scales[n * 8 + is] as i8 as f32 * q1 as f32;
            out[n * 128 + l + 32] = d * scales[n * 8 + is + 2] as i8 as f32 * q2 as f32;
            out[n * 128 + l + 64] = d * scales[n * 8 + is + 4] as i8 as f32 * q3 as f32;
            out[n * 128 + l + 96] = d * scales[n * 8 + is + 6] as i8 as f32 * q4 as f32;
        }
    }
    out
}

use std::collections::HashMap;

/// Load every tensor by name, dequantized.
pub fn load_tensors(path: &str) -> io::Result<HashMap<String, (Vec<u64>, Vec<f32>)>> {
    let infos = list_tensors(path)?;
    let start = data_start(path)?;
    let raw = std::fs::read(path)?;
    let mut map = HashMap::new();
    for info in infos {
        let count: usize = info.shape.iter().product::<u64>() as usize;
        let bytes = tensor_bytes(info.kind, count);
        let begin = (start + info.offset) as usize;
        let values = dequantize_tensor(&raw[begin..begin + bytes], info.kind, count);
        map.insert(info.name.clone(), (info.shape.clone(), values));
    }
    Ok(map)
}

fn rows(values: &[f32], cols: usize) -> Vec<Vec<f32>> {
    values.chunks_exact(cols).map(|c| c.to_vec()).collect()
}

/// Assemble the Model from the GGUF tensors by name.
pub fn load_model(path: &str) -> io::Result<Model> {
    let tensors = load_tensors(path)?;
    let cfg = ModelConfig::default();
    let emb = cfg.embedding_length;
    let get = |name: &str| -> Vec<f32> {
        tensors.get(name).map(|(_, v)| v.clone()).unwrap_or_default()
    };
    let mut blocks = Vec::new();
    for i in 0..cfg.block_count {
        let p = format!("blk.{}", i);
        blocks.push(BlockWeights {
            attn_norm: get(&format!("{}.attn_norm.weight", p)),
            attn_q: rows(&get(&format!("{}.attn_q.weight", p)), emb),
            attn_k: rows(&get(&format!("{}.attn_k.weight", p)), emb),
            attn_v: rows(&get(&format!("{}.attn_v.weight", p)), emb),
            attn_output: rows(&get(&format!("{}.attn_output.weight", p)), emb),
            ffn_norm: get(&format!("{}.ffn_norm.weight", p)),
            ffn_gate: rows(&get(&format!("{}.ffn_gate.weight", p)), emb),
            ffn_up: rows(&get(&format!("{}.ffn_up.weight", p)), emb),
            ffn_down: rows(&get(&format!("{}.ffn_down.weight", p)), cfg.feed_forward_length),
        });
    }
    Ok(Model {
        config: cfg.clone(),
        token_embedding: rows(&get("token_embd.weight"), emb),
        blocks,
        output_norm: get("output_norm.weight"),
    })
}

/// Generate tokens: forward, sample, repeat.
pub fn generate(model: &Model, prompt_tokens: &[usize], max_new: usize, flags: &LlamaFlags) -> Vec<usize> {
    let mut caches: Vec<KvCache> = (0..model.config.block_count).map(|_| KvCache::default()).collect();
    let mut tokens = prompt_tokens.to_vec();
    let mut seed = if flags.seed >= 0 { flags.seed as u64 } else { 42 };
    for position in 0..tokens.len() {
        let _ = forward(model, tokens[position], position, &mut caches);
    }
    for _ in 0..max_new {
        let position = tokens.len() - 1;
        let logits = forward(model, *tokens.last().unwrap(), position, &mut caches);
        let next = if flags.temp <= 0.01 {
            sample_greedy(&logits)
        } else {
            sample_top_p(&logits, flags.temp, flags.top_p, &mut seed)
        };
        tokens.push(next);
    }
    tokens
}

/// BPE tokenizer from the GGUF metadata: tokens + merges.
#[derive(Debug, Default)]
pub struct Tokenizer {
    pub tokens: Vec<String>,
    pub merges: Vec<(String, String)>,
    pub eos: usize,
    pub bos: usize,
}

impl Tokenizer {
    pub fn decode(&self, ids: &[usize]) -> String {
        ids.iter()
            .filter_map(|id| self.tokens.get(*id))
            .cloned()
            .collect::<Vec<_>>()
            .join("")
            .replace("\u{2581}", " ")
    }

    pub fn encode(&self, text: &str) -> Vec<usize> {
        // Greedy longest-match over the vocabulary; BPE merges
        // refine this in the next step of the ladder.
        let mut ids = Vec::new();
        let mut rest = text.to_string();
        while !rest.is_empty() {
            let mut best: Option<(usize, usize)> = None;
            for (id, token) in self.tokens.iter().enumerate() {
                let clean = token.replace("\u{2581}", " ");
                if !clean.is_empty() && rest.starts_with(&clean) {
                    if best.map(|(_, len)| clean.len() > len).unwrap_or(true) {
                        best = Some((id, clean.len()));
                    }
                }
            }
            match best {
                Some((id, len)) => {
                    ids.push(id);
                    rest = rest[len..].to_string();
                }
                None => {
                    rest = rest.chars().skip(1).collect();
                }
            }
        }
        ids
    }
}
