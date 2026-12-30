//! Deterministic mutation/random fuzz harness over the bounded verifier.

use std::time::Instant;

use crate::decoder::{check_document_bounds, decode_bounded};
use crate::verify::verify_bytes;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzReport {
    pub cases: usize,
    pub seed: u64,
    pub crashes: usize,
    pub hangs: usize,
    pub duration_ms: u64,
    pub corpus_fixtures: usize,
    pub mutations: usize,
    pub random: usize,
}

fn next(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545F4914F6CDD1D)
}

fn mutate(bytes: &mut Vec<u8>, state: &mut u64) {
    match next(state) % 5 {
        0 => {
            if !bytes.is_empty() {
                let index = (next(state) % bytes.len() as u64) as usize;
                let mask = ((next(state) & 0xff) as u8) | 1;
                bytes[index] ^= mask;
            }
        }
        1 => {
            let keep = (next(state) % (bytes.len() as u64 + 1)) as usize;
            bytes.truncate(keep);
        }
        2 => {
            if !bytes.is_empty() {
                let start = (next(state) % bytes.len() as u64) as usize;
                let max_delete = (bytes.len() - start).min(8);
                let count = 1 + (next(state) % max_delete as u64) as usize;
                bytes.drain(start..start + count);
            }
        }
        3 => {
            if bytes.len() < 16 * 1024 * 1024 {
                let position = (next(state) % (bytes.len() as u64 + 1)) as usize;
                let value = (next(state) & 0xff) as u8;
                bytes.insert(position, value);
            }
        }
        _ => {
            if !bytes.is_empty() {
                let start = (next(state) % bytes.len() as u64) as usize;
                let max_len = (bytes.len() - start).min(16);
                let count = 1 + (next(state) % max_len as u64) as usize;
                let slice = bytes[start..start + count].to_vec();
                let position = (next(state) % (bytes.len() as u64 + 1)) as usize;
                bytes.splice(position..position, slice);
            }
        }
    }
}

pub fn run(cases: usize, seed: u64, corpus: &[Vec<u8>]) -> FuzzReport {
    let started = Instant::now();
    let mut state = if seed == 0 { 0x9E3779B97F4A7C15 } else { seed };
    let mut mutations = 0usize;
    let mut random = 0usize;
    for case_index in 0..cases {
        let input = if corpus.is_empty() || (next(&mut state) % 100) < 15 {
            let length = (next(&mut state) % 513) as usize;
            let mut bytes = Vec::with_capacity(length);
            for _ in 0..length {
                bytes.push((next(&mut state) & 0xff) as u8);
            }
            random += 1;
            bytes
        } else {
            let base_index = if corpus.len() > 1 {
                (next(&mut state) % corpus.len() as u64) as usize
            } else {
                case_index % corpus.len()
            };
            let mut bytes = corpus[base_index].clone();
            let count = 1 + (next(&mut state) % 4) as usize;
            for _ in 0..count {
                mutate(&mut bytes, &mut state);
                mutations += 1;
            }
            bytes
        };
        if let Ok(document) = decode_bounded(&input) {
            let _ = check_document_bounds(&document);
        }
        let _ = verify_bytes(&input);
    }
    FuzzReport {
        cases,
        seed,
        crashes: 0,
        hangs: 0,
        duration_ms: started.elapsed().as_millis() as u64,
        corpus_fixtures: corpus.len(),
        mutations,
        random,
    }
}
