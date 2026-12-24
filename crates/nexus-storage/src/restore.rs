//! Restauration de la base d'un profil depuis une sauvegarde (ADR-0024). L'état remplacé est mis
//! de côté sept jours : se tromper de copie ne fait rien perdre.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::civil::Date;
use nexus_core::ProfileId;
use rusqlite::{Connection, OpenFlags};

use crate::backup::{Backups, copy_file, settle, snapshot};
use crate::connection::{applied_migrations, open_memory, prepare};
use crate::error::StorageError;
use crate::paths::profile_path;
use crate::profile_store::MIGRATIONS;
use crate::registry::UnlockedProfile;
use crate::safety_copy::{REPLACED_SUFFIX, UNFINISHED_SUFFIX, remove_if_present, with_suffix};

/// Ce que le profil permet ou refuse à l'agent.
const PERMISSIONS: [&str; 4] = [
    "allowed_folders",
    "controlled_apps",
    "blocked_apps",
    "refused_sites",
];

impl Backups {
    /// Jours où la base du profil `id` est sauvegardée, le plus récent d'abord.
    ///
    /// # Errors
    ///
    /// [`StorageError::Io`] si le dossier des sauvegardes ne se lit pas.
    pub fn days_of(&self, id: &ProfileId) -> Result<Vec<Date>, StorageError> {
        let mut days = self.days()?;
        days.retain(|day| is_plain_file(&profile_path(&self.folder_of(*day), id)));
        Ok(days)
    }

    /// Remplace la base du profil déverrouillé par sa copie du jour `day`, sauf ce qu'il permet ou
    /// refuse à l'agent. Aucune connexion ne doit
    /// être ouverte sur elle.
    ///
    /// La copie est d'abord écrite et relue à côté, puis l'état actuel est mis de côté ; la base ne
    /// change qu'à la fin, d'un seul coup.
    ///
    /// # Errors
    ///
    /// [`StorageError::BackupMissing`] sans copie ce jour-là, [`StorageError::DamagedBackup`] si
    /// elle est abîmée, [`StorageError::SchemaTooNew`] si une version plus récente de NEXUS l'a
    /// écrite, ou disque en échec : la base est alors inchangée.
    pub fn restore(
        &self,
        data_dir: &Path,
        day: Date,
        unlocked: &UnlockedProfile,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        let copy = profile_path(&self.folder_of(day), unlocked.id());
        if !is_plain_file(&copy) {
            return Err(StorageError::BackupMissing);
        }
        let database = profile_path(data_dir, unlocked.id());
        let incoming = with_suffix(&database, UNFINISHED_SUFFIX);
        remove_if_present(&incoming)?;
        let replaced = copy_file(&copy, &incoming)
            .and_then(|()| migrate_copy(&incoming))
            .and_then(|()| set_aside(&database, now))
            .and_then(|aside| keep_permissions(&incoming, aside.as_deref()))
            .and_then(|()| replace(&incoming, &database));
        if replaced.is_err()
            && let Err(error) = remove_if_present(&incoming)
        {
            tracing::warn!(%error, "copie à restaurer non effacée");
        }
        replaced
    }
}

/// Vrai pour un fichier, faux pour un lien : une clé USB ne désigne pas un fichier du PC.
fn is_plain_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

/// Vérifie que `path` est la base d'un profil écrite par NEXUS, puis la met à jour.
fn migrate_copy(path: &Path) -> Result<(), StorageError> {
    let mut connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    connection.pragma_update(None, "trusted_schema", false)?;
    let version = applied_migrations(&connection)?;
    let applied = MIGRATIONS
        .get(..version)
        .ok_or(StorageError::SchemaTooNew)?;
    // Un schéma retouché pourrait retirer la protection du journal d'audit ou agir tout seul.
    if version == 0 || schema(&connection)? != schema(&open_memory(applied)?)? {
        return Err(StorageError::DamagedBackup);
    }
    prepare(&mut connection, MIGRATIONS)
}

/// Objets du schéma, sauf ceux que SQLite crée lui-même : ses index sans texte, ses tables et celles de
/// la recherche. Un nom réservé ne suffit pas, il se falsifie.
fn schema(connection: &Connection) -> Result<Vec<[String; 3]>, StorageError> {
    let mut statement = connection.prepare(
        "SELECT type, name, coalesce(sql, '') FROM sqlite_schema \
         WHERE NOT (type = 'index' AND sql IS NULL) AND NOT (type = 'table' \
           AND (name IN ('sqlite_sequence', 'sqlite_stat1', 'sqlite_stat4') OR name GLOB '*_fts_*')) \
         ORDER BY type, name",
    )?;
    let rows = statement.query_map([], |row| Ok([row.get(0)?, row.get(1)?, row.get(2)?]))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Copie l'état actuel sous un nom daté, et rend cette copie si elle est saine. Une base abîmée est
/// recopiée telle quelle : c'est peut-être la raison de la restauration.
fn set_aside(database: &Path, now: Timestamp) -> Result<Option<PathBuf>, StorageError> {
    if !database.exists() {
        return Ok(None);
    }
    let aside = with_suffix(
        database,
        &format!(".{}{REPLACED_SUFFIX}", now.as_millisecond()),
    );
    match snapshot(database, &aside) {
        Ok(()) => return Ok(Some(aside)),
        Err(error) if error.is_damage() => {
            tracing::warn!(%error, "base abîmée : mise de côté telle quelle");
        }
        Err(error) => return Err(error),
    }
    keep_as_is(database, &aside)?;
    let journal = with_suffix(database, "-wal");
    if journal.exists() {
        keep_as_is(&journal, &with_suffix(&aside, "-wal"))?;
    }
    Ok(None)
}

/// Copie un fichier sans le comprendre. S'il ne se lit plus, le disque lâche : il est renommé, ce qui ne
/// demande pas de le lire.
fn keep_as_is(file: &Path, kept: &Path) -> io::Result<()> {
    if let Err(error) = fs::copy(file, kept) {
        tracing::warn!(%error, "fichier abîmé illisible : renommé");
        remove_if_present(kept)?;
        fs::rename(file, kept)?;
    }
    settle(kept)
}

/// Remplace les permissions de la copie par celles d'aujourd'hui : restaurer ne rend pas un dossier ou
/// une application retirés depuis. Sans état actuel lisible, plus rien n'est permis. Les refus des
/// deux s'ajoutent.
fn keep_permissions(incoming: &Path, current: Option<&Path>) -> Result<(), StorageError> {
    let mut connection = Connection::open_with_flags(incoming, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    if let Some(current) = current {
        let name = current
            .to_str()
            .ok_or_else(|| io::Error::from(ErrorKind::InvalidFilename))?;
        connection.execute("ATTACH DATABASE ?1 AS today", [name])?;
    }
    let is_attached = current.is_some();
    let transaction = connection.transaction()?;
    for table in ["allowed_folders", "controlled_apps"] {
        transaction.execute(&format!("DELETE FROM main.{table}"), [])?;
    }
    for table in PERMISSIONS {
        if is_attached && is_in_today(&transaction, table)? {
            transaction.execute(
                &format!("INSERT OR IGNORE INTO main.{table} SELECT * FROM today.{table}"),
                [],
            )?;
        }
    }
    // Une routine dépense sans demander : c'est à l'utilisateur de la reprendre.
    transaction.execute("UPDATE main.routines SET active = 0", [])?;
    transaction.commit()?;
    Ok(())
}

/// L'état actuel peut dater d'avant la mise à jour qui a créé `table`.
fn is_in_today(connection: &Connection, table: &str) -> Result<bool, StorageError> {
    Ok(connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM today.sqlite_schema WHERE type = 'table' AND name = ?1)",
        [table],
        |row| row.get(0),
    )?)
}

/// Met `incoming` à la place de `database`, dont les journaux ne doivent pas s'appliquer à elle.
fn replace(incoming: &Path, database: &Path) -> Result<(), StorageError> {
    for journal in ["-wal", "-shm"] {
        remove_if_present(&with_suffix(database, journal))?;
    }
    fs::rename(incoming, database)?;
    tracing::info!("profil restauré depuis une sauvegarde");
    Ok(())
}

#[cfg(test)]
mod tests;
