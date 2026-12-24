//! Sauvegardes, montrées dans les paramètres généraux (ADR-0024).

use serde::Serialize;

/// Dernières sauvegardes. Les jours sont au format `2026-12-24`, heure de Paris.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatusDto {
    /// Dernier jour sauvegardé sur le PC.
    pub last_local: Option<String>,
    /// Dossier choisi pour la seconde copie.
    pub folder: Option<String>,
    /// Faux si le disque est débranché ou si le dossier des sauvegardes n'y est plus.
    pub folder_available: bool,
    /// Dernier jour recopié dans ce dossier, s'il est lisible.
    pub last_in_folder: Option<String>,
}
