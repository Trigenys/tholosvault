// Pilote de la bibliothèque Rust amont, compilée sans modification.
use seq_chunking::{ChunkingConfig, SeqChunking, SeqOpMode};

fn main() {
    let a: Vec<_> = std::env::args().collect();
    assert_eq!(a.len(), 8);
    let num = |i: usize| a[i].parse::<u64>().unwrap();
    let config = ChunkingConfig {
        min_block_size: num(1),
        max_block_size: num(2),
        avg_block_size: num(1) + (num(2) - num(1)) / 2,
        seq_threshold: num(3),
        jump_trigger: num(4),
        jump_size: num(5),
        op_mode: if a[6] == "inc" {
            SeqOpMode::Increasing
        } else {
            SeqOpMode::Decreasing
        },
    };
    let chunker = SeqChunking::from_config(config);
    let bytes = std::fs::read(&a[7]).unwrap();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let n = chunker.find_cutpoint(&bytes[pos..], (bytes.len() - pos) as u64) as usize;
        assert!(n > 0 && n <= bytes.len() - pos);
        pos += n;
        println!("{pos}");
    }
}
