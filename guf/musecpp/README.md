# MuseCpp

GGUF interpreter in Rust, inside GrifoAgente.
Named in honor of Muse, who accepted the crazy job.

Ladder, one proven step at a time:
1. Read a GGUF and show what is inside (metadata, tensors).
2. One tensor at a time (dequantize).
3. One layer (attention, feed-forward).
4. Generate one token.
5. Generate text, audit with Sentinela on our own engine.

Calculated madness: JS to design, Rust to stay.
