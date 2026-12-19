//! Prueba de humo del reproductor de stems con hardware real y salida silenciosa.
//! Uso: cargo run -p mgh-audio --example engine_stems_smoke -- <carpeta-stems> [entrada] [salida]
use mgh_audio::AudioEngine;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(args.first().expect("carpeta de stems con .wav"));
    let engine = AudioEngine::new();
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("leer carpeta") {
        let path = entry.expect("entrada").path();
        if path.extension().and_then(|e| e.to_str()) == Some("wav") {
            let kind = path.file_stem().unwrap().to_string_lossy().to_string();
            files.push((kind, path));
        }
    }
    let info = engine.load_stems(&files).expect("cargar stems");
    println!(
        "Stems cargados: {} ({:.0} ms, {} Hz)",
        info.stems.join(", "),
        info.duration_ms,
        info.sample_rate
    );
    let input = args.get(1).cloned();
    let output = args.get(2).cloned();
    engine.set_stem_gain("guitar", 0.0).expect("gain");
    engine
        .start_processing(input, output, Some(1.0), Some(0.0))
        .expect("motor");
    engine.play_stems().expect("play");
    std::thread::sleep(Duration::from_millis(500));
    let info = engine.player_info();
    println!(
        "Reproduciendo={} posición={:.1} ms / {:.0} ms",
        info.playing, info.position_ms, info.duration_ms
    );
    assert!(info.position_ms > 300.0, "la posición no avanzó: {info:?}");

    // Mide la velocidad efectiva del transporte a 1×, 0.75× y 1.25×.
    for (speed, expected) in [(1.0f32, 1.0f64), (0.75, 0.75), (1.25, 1.25)] {
        engine.set_stem_speed(speed).expect("velocidad");
        std::thread::sleep(Duration::from_millis(250));
        let t0 = Instant::now();
        let a = engine.player_info().position_ms;
        std::thread::sleep(Duration::from_millis(900));
        let b = engine.player_info().position_ms;
        let wall_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let ratio = (b - a) / wall_ms;
        println!(
            "Velocidad {speed:.2}×: avance {ratio:.3}× ({:.1} ms en {:.0} ms)",
            b - a,
            wall_ms
        );
        assert!(
            (ratio - expected).abs() < 0.15,
            "velocidad {speed}: avance {ratio} (esperado {expected})"
        );
    }

    engine.seek_stems(1000.0);
    std::thread::sleep(Duration::from_millis(200));
    let info = engine.player_info();
    println!("Tras seek: posición={:.1} ms", info.position_ms);
    assert!(
        (info.position_ms - 1000.0).abs() < 600.0,
        "seek falló: {info:?}"
    );
    engine.pause_stems();
    std::thread::sleep(Duration::from_millis(150));
    let info = engine.player_info();
    println!(
        "En pausa: reproduciendo={} posición={:.1} ms",
        info.playing, info.position_ms
    );
    assert!(!info.playing);
    engine.stop_processing();
    println!("Motor detenido.");
}
