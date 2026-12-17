// Sans cet attribut, une console s'ouvrirait à côté de NEXUS en version de production.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> tauri::Result<()> {
    nexus_lib::run()
}
