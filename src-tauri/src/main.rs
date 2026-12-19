// Evita abrir una consola extra en Windows en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    my_guitar_home_lib::run()
}
