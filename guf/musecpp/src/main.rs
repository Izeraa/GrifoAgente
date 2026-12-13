use std::env;

fn main() {
    let path = env::args().nth(1).expect("usage: musecpp <model.gguf>");
    match musecpp::read_header(&path) {
        Ok(h) => println!("GGUF v{}: {} tensors, {} metadata", h.version, h.tensor_count, h.metadata_count),
        Err(e) => eprintln!("error: {}", e),
    }
}
