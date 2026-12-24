//! Souvenirs du profil, tels que l'interface les montre (ADR-0027).

use nexus_core::similar_groups;
use nexus_storage::{Memory, MemoryWriter, OutsideContent};
use serde::Serialize;

/// Auteur d'un souvenir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MemoryWriterDto {
    Conversation,
    Routine,
    User,
}

impl MemoryWriterDto {
    const fn of(writer: MemoryWriter) -> Option<Self> {
        match writer {
            MemoryWriter::Conversation => Some(Self::Conversation),
            MemoryWriter::Routine => Some(Self::Routine),
            MemoryWriter::User => Some(Self::User),
            MemoryWriter::Unknown => None,
        }
    }
}

/// Contenu extérieur reçu avant l'écriture d'un souvenir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OutsideSourceDto {
    File,
    Web,
    Screen,
}

/// Souvenir, avec sa provenance. Il cite la vie du profil : pas de `Debug`.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDto {
    pub id: i64,
    pub content: String,
    /// Instant RFC 3339, en UTC.
    pub updated_at: String,
    /// `None` pour un souvenir d'avant l'enregistrement des provenances.
    pub writer: Option<MemoryWriterDto>,
    pub outside: Vec<OutsideSourceDto>,
    /// Numéro partagé par les souvenirs qui se ressemblent.
    pub group: Option<usize>,
}

/// Souvenirs à montrer, ceux qui se ressemblent reliés par un numéro.
pub(crate) fn memory_list(memories: Vec<Memory>) -> Vec<MemoryDto> {
    let texts: Vec<&str> = memories.iter().map(|m| m.content.as_str()).collect();
    let groups = similar_groups(&texts);
    memories
        .into_iter()
        .zip(groups)
        .map(|(memory, group)| MemoryDto {
            id: memory.id.as_i64(),
            updated_at: memory.updated_at.to_string(),
            writer: MemoryWriterDto::of(memory.source.writer),
            outside: outside_list(memory.source.outside),
            content: memory.content,
            group,
        })
        .collect()
}

fn outside_list(outside: OutsideContent) -> Vec<OutsideSourceDto> {
    [
        (outside.file, OutsideSourceDto::File),
        (outside.web, OutsideSourceDto::Web),
        (outside.screen, OutsideSourceDto::Screen),
    ]
    .into_iter()
    .filter_map(|(is_read, source)| is_read.then_some(source))
    .collect()
}
