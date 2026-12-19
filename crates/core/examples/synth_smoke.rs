//! Renderiza un MIDI a WAV con el SoundFont del repo (para probar el synth nativo).
//! Uso: cargo run -p mgh-core --example synth_smoke -- <archivo.mid> <salida.wav>
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let midi_path = args.first().expect("archivo .mid");
    let out_path = args.get(1).expect("salida .wav");
    let sf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../resources/soundfont/sonivox.sf2");
    let midi = std::fs::read(midi_path).expect("leer midi");
    let out = std::path::PathBuf::from(out_path);
    let _ = std::fs::remove_file(&out);
    match mgh_core::synth::render_midi_to_wav(&midi, &sf, &out, 44100) {
        Ok(info) => {
            println!("Render OK: {info:?}");
            let cached =
                mgh_core::synth::render_midi_to_wav(&midi, &sf, &out, 44100).expect("cached");
            assert!(cached.cached && cached.frames == info.frames);
        }
        Err(err) => {
            eprintln!("Error: {err}");
            std::process::exit(1);
        }
    }
}
