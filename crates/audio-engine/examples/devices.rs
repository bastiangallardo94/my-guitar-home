//! Utilidad de desarrollo: lista los dispositivos de audio que ve CPAL.
//! Uso: cargo run -p mgh-audio --example devices
fn main() {
    let engine = mgh_audio::AudioEngine::new();
    let d = engine.list_devices();
    println!("Entradas:");
    for i in &d.inputs {
        println!("  - {i}");
    }
    println!("Salidas:");
    for o in &d.outputs {
        println!("  - {o}");
    }
    println!("Predeterminada entrada: {:?}", d.default_input);
    println!("Predeterminada salida:  {:?}", d.default_output);
    println!("Frecuencia del sistema: {:?}", d.default_sample_rate);
}
