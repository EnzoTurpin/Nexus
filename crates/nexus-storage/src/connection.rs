//! Ouverture des bases et migrations (ADR-0006).
//!
//! Chaque base porte sa version de schéma dans `PRAGMA user_version`. Une migration s'applique
//! dans une transaction qui fixe aussi la nouvelle version ; celles d'une même ouverture passent
//! toutes ou aucune.

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

use crate::error::StorageError;
use crate::safety_copy;

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Ouvre une base sur disque, en créant son dossier, en mode WAL, puis la migre, après l'avoir copiée.
pub(crate) fn open_file(path: &Path, migrations: &[&str]) -> Result<Connection, StorageError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut connection = Connection::open(path)?;
    let mode: String =
        connection.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
    if !mode.eq_ignore_ascii_case("wal") {
        return Err(StorageError::WalUnavailable);
    }
    connection.busy_timeout(BUSY_TIMEOUT)?;
    let version = applied_migrations(&connection)?;
    if version > 0 && version < migrations.len() {
        safety_copy::save(&connection, path)?;
    }
    prepare(&mut connection, migrations)?;
    Ok(connection)
}

/// Vrai si la base n'existe pas ou n'a aucun schéma.
pub(crate) fn is_blank(path: &Path) -> Result<bool, StorageError> {
    if !path.exists() {
        return Ok(true);
    }
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    Ok(applied_migrations(&connection)? == 0)
}

/// Ouvre une base en mémoire, migrée : pour les tests et les essais.
pub(crate) fn open_memory(migrations: &[&str]) -> Result<Connection, StorageError> {
    let mut connection = Connection::open_in_memory()?;
    prepare(&mut connection, migrations)?;
    Ok(connection)
}

/// Réglages de chaque connexion, puis migrations.
///
/// - `busy_timeout` : une écriture concurrente attend au lieu d'échouer aussitôt ;
/// - `recursive_triggers` : un `INSERT OR REPLACE` déclenche aussi les triggers de suppression,
///   et ne peut donc pas contourner l'ajout seul ;
/// - `secure_delete` : un contenu supprimé, comme un souvenir oublié, est écrasé dans la
///   base ; le journal WAL peut en garder une copie jusqu'au prochain point de contrôle.
pub(crate) fn prepare(
    connection: &mut Connection,
    migrations: &[&str],
) -> Result<(), StorageError> {
    connection.busy_timeout(BUSY_TIMEOUT)?;
    connection.pragma_update(None, "foreign_keys", true)?;
    connection.pragma_update(None, "recursive_triggers", true)?;
    connection.pragma_update(None, "secure_delete", true)?;
    migrate(connection, migrations)
}

/// Version du schéma, égale au nombre de migrations déjà appliquées.
pub(crate) fn applied_migrations(connection: &Connection) -> Result<usize, StorageError> {
    let current: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    usize::try_from(current).map_err(|_| StorageError::CorruptValue)
}

/// Applique les migrations manquantes, dans l'ordre ; `migrations[i]` mène à la version `i + 1`.
///
/// Elles passent toutes ou aucune : une base arrêtée à mi-chemin serait recopiée à l'ouverture
/// suivante, à la place de la copie d'avant la mise à jour.
fn migrate(connection: &mut Connection, migrations: &[&str]) -> Result<(), StorageError> {
    let applied = applied_migrations(connection)?;
    if applied > migrations.len() {
        return Err(StorageError::SchemaTooNew);
    }
    let transaction = connection.transaction()?;
    for (index, sql) in migrations.iter().enumerate().skip(applied) {
        let version = i64::try_from(index + 1).map_err(|_| StorageError::OutOfRange)?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", version)?;
    }
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE_TABLE: &[&str] = &["CREATE TABLE a (x INTEGER);"];

    fn user_version(connection: &Connection) -> i64 {
        connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("version lisible")
    }

    #[test]
    fn should_set_user_version_when_migrated() {
        // Arrange
        let migrations = &["CREATE TABLE a (x INTEGER);", "CREATE TABLE b (y INTEGER);"];

        // Act
        let connection = open_memory(migrations).expect("base migrée");

        // Assert
        assert_eq!(user_version(&connection), 2);
    }

    #[test]
    fn should_not_reapply_when_already_migrated() {
        // Arrange
        let mut connection = open_memory(ONE_TABLE).expect("base migrée");

        // Act
        let result = migrate(&mut connection, ONE_TABLE);

        // Assert
        assert!(result.is_ok());
    }

    #[test]
    fn should_reject_database_when_schema_is_newer() {
        // Arrange
        let mut connection = open_memory(ONE_TABLE).expect("base migrée");

        // Act
        let result = migrate(&mut connection, &[]);

        // Assert
        assert!(matches!(result, Err(StorageError::SchemaTooNew)));
    }

    #[test]
    fn should_fail_when_migration_is_invalid() {
        // Arrange
        let mut connection = open_memory(ONE_TABLE).expect("base migrée");
        let migrations = &["CREATE TABLE a (x INTEGER);", "CREATE TABLE a (x INTEGER);"];

        // Act
        let result = migrate(&mut connection, migrations);

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_keep_version_when_migration_fails() {
        // Arrange
        let mut connection = open_memory(ONE_TABLE).expect("base migrée");
        let migrations = &["CREATE TABLE a (x INTEGER);", "CREATE TABLE a (x INTEGER);"];
        let _failed = migrate(&mut connection, migrations);

        // Act
        let version = user_version(&connection);

        // Assert
        assert_eq!(version, 1);
    }

    #[test]
    fn should_undo_every_step_when_a_later_one_fails() {
        // Arrange
        let mut connection = open_memory(ONE_TABLE).expect("base migrée");
        let migrations = &[ONE_TABLE[0], "CREATE TABLE b (y INTEGER);", "INVALIDE;"];

        // Act
        let result = migrate(&mut connection, migrations);

        // Assert
        assert!(result.is_err());
        assert_eq!(user_version(&connection), 1);
    }

    #[test]
    fn should_enable_foreign_keys_when_opened() {
        // Arrange
        let connection = open_memory(ONE_TABLE).expect("base migrée");

        // Act
        let enabled: bool = connection
            .pragma_query_value(None, "foreign_keys", |row| row.get(0))
            .expect("pragma lisible");

        // Assert
        assert!(enabled);
    }

    #[test]
    fn should_enable_recursive_triggers_when_opened() {
        // Arrange
        let connection = open_memory(ONE_TABLE).expect("base migrée");

        // Act
        let enabled: bool = connection
            .pragma_query_value(None, "recursive_triggers", |row| row.get(0))
            .expect("pragma lisible");

        // Assert
        assert!(enabled);
    }

    #[test]
    fn should_enable_secure_delete_when_opened() {
        // Arrange
        let connection = open_memory(ONE_TABLE).expect("base migrée");

        // Act
        let enabled: bool = connection
            .pragma_query_value(None, "secure_delete", |row| row.get(0))
            .expect("pragma lisible");

        // Assert
        assert!(enabled);
    }
}
