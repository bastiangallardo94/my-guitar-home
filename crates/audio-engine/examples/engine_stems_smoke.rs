//! Prueba de humo del reproductor de stems con hardware real y salida silenciosa.
//! Uso: cargo run -p mgh-audio --example engine_stems_smoke -- <carpeta-stems> [entrada] [salida]
use mgh_audio::AudioEngine;
use std::path::PathBuf;
use std::time::Duration;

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
    std::thread::sleep(Duration::from_millis(800));
    let info = engine.player_info();
    println!(
        "Reproduciendo={} posición={:.1} ms / {:.0} ms",
        info.playing, info.position_ms, info.duration_ms
    );
    assert!(info.position_ms > 300.0, "la posición no avanzó: {info:?}");
    engine.seek_stems(6000.0);
    std::thread::sleep(Duration::from_millis(150));
    let info = engine.player_info();
    println!("Tras seek: posición={:.1} ms", info.position_ms);
    assert!(info.position_ms > 5800.0, "seek falló: {info:?}");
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
