//! Bench do núcleo Android: hash e parse de manifesto.
//!
//! Serve para medir `opt-level` (tamanho contra tempo) sem aparelho:
//! `scripts/bench_opt_level.py` compila este exemplo e a biblioteca
//! com `opt-level` 3 e `s` e compara tamanho e tempo. Também pode
//! correr direto: `cargo run --release -p recomp-sync-android
//! --example bench_core`.

use std::hint::black_box;
use std::time::Instant;

// Inclui os módulos direto, sem rlib: adicionar "rlib" ao crate-type
// inflava o .so final em cerca de 76 KiB na medição de 2026-12-25.
#[allow(dead_code)]
#[path = "../src/core.rs"]
mod core;
#[allow(dead_code)]
#[path = "../src/glob.rs"]
mod glob;
#[allow(dead_code)]
#[path = "../src/plan.rs"]
mod plan;

use glob::PreparedInclude;
use plan::{plan_sync_json, sha256_hex};

fn manifesto(n: usize, mtime_base: u64, com_hash: bool) -> String {
    let mut out = String::from("[");
    for i in 0..n {
        if i > 0 {
            out.push(',');
        }
        let hash = if com_hash {
            format!("\"{:064x}\"", i as u64 * 2654435761)
        } else {
            "null".to_string()
        };
        out.push_str(&format!(
            "{{\"rel\":\"pasta{i}/save{i}.sav\",\"size\":{},\"mtime\":{},\"sha256\":{hash}}}",
            1024 + i,
            mtime_base + (i as u64 % 7)
        ));
    }
    out.push(']');
    out
}

fn main() {
    // Hash: 8 MiB, 30 voltas.
    let dados: Vec<u8> = (0..8 * 1024 * 1024u32).map(|i| (i % 251) as u8).collect();
    let inicio = Instant::now();
    let mut ultimo = String::new();
    for _ in 0..30 {
        ultimo = sha256_hex(black_box(&dados));
    }
    let hash_ms = inicio.elapsed().as_secs_f64() * 1000.0;
    println!("hash_ms={hash_ms:.2} hash={}", &ultimo[..16]);

    // Parse + plano: manifestos de 2000 entradas, 200 voltas.
    let local = manifesto(2000, 1_700_000_000, false);
    let remoto = manifesto(2000, 1_700_000_100, true);
    let inicio = Instant::now();
    let mut tamanho = 0usize;
    for _ in 0..200 {
        let plano = plan_sync_json(black_box(&local), black_box(&remoto), "[\"*.sav\"]")
            .expect("plano do bench");
        tamanho += plano.len();
    }
    let parse_ms = inicio.elapsed().as_secs_f64() * 1000.0;
    println!("parse_ms={parse_ms:.2} plano_bytes={tamanho}");

    // Glob preparado: 200 mil casamentos contra padrões do perfil.
    let include = PreparedInclude::new(Some(&[
        "*.sav".to_string(),
        "profile*.jkr".to_string(),
        "[a-z]*.dat".to_string(),
    ]));
    let textos: Vec<String> = (0..1000).map(|i| format!("pasta{i}/save{i}.sav")).collect();
    let inicio = Instant::now();
    let mut casou = 0usize;
    for _ in 0..200 {
        for t in &textos {
            if include.matches(black_box(t)) {
                casou += 1;
            }
        }
    }
    let glob_ms = inicio.elapsed().as_secs_f64() * 1000.0;
    println!("glob_ms={glob_ms:.2} casou={casou}");
}
