//! Prueba de humo del motor nativo con hardware real (salida silenciosa).
//! Uso: cargo run -p mgh-audio --example engine_smoke -- [entrada] [salida]
//! Sin argumentos usa los dispositivos predeterminados. El volumen de salida
//! se deja en 0 para no generar sonido durante la prueba.
use mgh_audio::{AudioEngine, FxNodeSpec};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let engine = AudioEngine::new();
    let devices = engine.list_devices();
    let input = args
        .first()
        .cloned()
        .or_else(|| devices.default_input.clone());
    let output = args
        .get(1)
        .cloned()
        .or_else(|| devices.default_output.clone());
    println!("Entrada: {input:?}\nSalida:  {output:?}");

    let mut params = BTreeMap::new();
    params.insert("gain".to_string(), 55.0);
    params.insert("tone".to_string(), 50.0);
    params.insert("level".to_string(), 65.0);
    let specs = vec![FxNodeSpec {
        id: "smoke".into(),
        kind: "drive".into(),
        enabled: true,
        params,
    }];
    engine.set_fx_chain(&specs).expect("cadena");
    match engine.start_processing(input, output, Some(1.0), Some(0.0)) {
        Ok(info) => {
            println!("Motor iniciado: {info:?}");
            std::thread::sleep(std::time::Duration::from_millis(1600));
            let levels = engine.levels();
            println!(
                "Niveles: entrada={:.3} salida={:.3}",
                levels.input, levels.output
            );
            let p = Arc::new(AtomicBool::new(true));
            engine.set_fx_param("smoke", "gain", 70.0).expect("param");
            engine.set_fx_bypass("smoke", false).expect("bypass");
            println!(
                "Parámetro y bypass actualizados: {}",
                p.load(Ordering::Relaxed)
            );
            engine.stop_processing();
            println!("Motor detenido.");
        }
        Err(err) => {
            eprintln!("No se pudo iniciar el motor: {err}");
            std::process::exit(1);
        }
    }
}
