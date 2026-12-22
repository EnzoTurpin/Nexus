// Sans cet attribut, une console s'ouvrirait à côté de NEXUS en version de production.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> tauri::Result<ExitCode> {
    // Avant toute initialisation : ce processus-là ne fait que lire un document.
    if let Some(code) = nexus_lib::read_document(std::env::args()) {
        return Ok(ExitCode::from(code));
    }
    nexus_lib::run().map(|()| ExitCode::SUCCESS)
}
