//! Dossiers autorisés, montrés dans les réglages du profil (ADR-0018).

use serde::Serialize;

/// Dossier autorisé. Son chemin est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllowedFolderDto {
    pub id: i64,
    pub path: String,
    /// Faux si le dossier a disparu, a été remplacé ou n'est pas lisible.
    pub available: bool,
}
