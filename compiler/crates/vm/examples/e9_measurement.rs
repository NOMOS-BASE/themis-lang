//! Replay: `cargo run --release -p themis-vm --example e9_measurement`

use themis_vm::e9::{measure, ITERATIONS, REPEATS, SEED};

fn main() {
    println!("# E9 measurement: stack prototype baseline (DR-ARCH-D02)");
    println!("seed=0x{:016X}", SEED);
    println!("iterations={}", ITERATIONS);
    println!("repeats={}", REPEATS);
    let result = measure();
    for row in &result.programs {
        println!(
            "program={} instructions={} bytes={} median_ns={} ns_per_iter={:.1}",
            row.name,
            row.instruction_count,
            row.byte_size,
            row.median_ns,
            row.median_ns as f64 / ITERATIONS as f64,
        );
    }
    println!(
        "total instructions={} bytes={} median_corpus_ns={} corpus_ns_per_iter={:.1}",
        result.total_instruction_count,
        result.total_byte_size,
        result.median_corpus_ns,
        result.median_corpus_ns as f64 / ITERATIONS as f64,
    );
}
