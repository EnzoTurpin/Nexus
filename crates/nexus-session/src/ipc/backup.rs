//! Sauvegardes, montrées dans les paramètres généraux (ADR-0024).

use serde::{Deserialize, Serialize};

/// Dernières sauvegardes. Les jours sont au format `2026-12-24`, heure de Paris.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatusDto {
    /// Dernier jour sauvegardé sur le PC.
    pub last_local: Option<String>,
    /// Noms des profils absents de cette dernière copie, base abîmée ou disparue.
    pub not_saved: Vec<String>,
    /// Dossier choisi pour la seconde copie.
    pub folder: Option<String>,
    /// Faux si le disque est débranché ou si le dossier des sauvegardes n'y est plus.
    pub folder_available: bool,
    /// Dernier jour recopié dans ce dossier, s'il est lisible.
    pub last_in_folder: Option<String>,
}

/// Emplacement d'une copie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackupPlace {
    Computer,
    Folder,
}

/// Copie d'un profil, telle que l'interface la montre puis la désigne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupCopyDto {
    pub place: BackupPlace,
    /// Autre installation de NEXUS dont vient la copie, sur le disque choisi ; rien pour celle-ci.
    pub installation: Option<String>,
    pub day: String,
}
