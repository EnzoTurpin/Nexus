//! Registre des profils (ADR-0013) : la base commune lue avant d'ouvrir un profil.

mod alarms;
mod app_state;
mod pin;
mod pin_failures;
mod pin_reset;
mod pin_update;
mod settings;
mod speech;
mod voice;
mod wake;

pub use alarms::{Alarm, AlarmState};
pub use pin::{PinCheck, UnlockedProfile};
pub use pin_reset::PinReset;
pub use speech::{SPEECH_VOICES, SpeechSettings};

use std::path::Path;

use jiff::Timestamp;
use nexus_core::{CapabilitySet, DisplayName, Profile, ProfileId};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};

use crate::connection;
use crate::convert::{micro_usd_from_i64, micro_usd_to_i64, to_millis};
use crate::error::StorageError;
use crate::paths::registry_path;

const MIGRATIONS: &[&str] = &[
    include_str!("../schema/registry_v1.sql"),
    include_str!("../schema/registry_v2.sql"),
    include_str!("../schema/registry_v3.sql"),
    include_str!("../schema/registry_v4.sql"),
    include_str!("../schema/registry_v5.sql"),
    include_str!("../schema/registry_v6.sql"),
    include_str!("../schema/registry_v7.sql"),
    include_str!("../schema/registry_v8.sql"),
];

const SELECT_PROFILE: &str =
    "SELECT id, display_name, autonomy, capabilities, monthly_budget_micros FROM profiles";

/// Base commune des profils : identité, réglages de sécurité et PIN.
pub struct ProfileRegistry {
    connection: Connection,
}

impl ProfileRegistry {
    /// Ouvre ou crée le registre dans le dossier de données.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si le dossier ou la base est inaccessible, ou si son schéma est trop
    /// récent.
    pub fn open(data_dir: &Path) -> Result<Self, StorageError> {
        let connection = connection::open_file(&registry_path(data_dir), MIGRATIONS)?;
        Ok(Self { connection })
    }

    /// Ouvre un registre vide en mémoire.
    ///
    /// # Errors
    ///
    /// [`StorageError::Sqlite`] si SQLite échoue.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        let connection = connection::open_memory(MIGRATIONS)?;
        Ok(Self { connection })
    }

    /// Enregistre un nouveau profil, sans PIN.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileAlreadyExists`] si l'identifiant est pris,
    /// [`StorageError::DisplayNameTaken`] si le nom se lit comme celui d'un autre profil.
    pub fn create(&mut self, profile: &Profile, now: Timestamp) -> Result<(), StorageError> {
        let budget = profile.monthly_budget.map(micro_usd_to_i64).transpose()?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists = transaction
            .query_row(
                "SELECT 1 FROM profiles WHERE id = ?1",
                [profile.id.as_str()],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if exists {
            return Err(StorageError::ProfileAlreadyExists);
        }
        check_name_free(&transaction, profile)?;
        transaction.execute(
            "INSERT INTO profiles (id, display_name, autonomy, capabilities, \
             monthly_budget_micros, created_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                profile.id.as_str(),
                profile.display_name.as_str(),
                profile.autonomy.as_str(),
                profile.capabilities.bits(),
                budget,
                to_millis(now),
            ],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Relit un profil.
    ///
    /// # Errors
    ///
    /// [`StorageError::ProfileNotFound`] si le profil n'existe pas.
    pub fn get(&self, id: &ProfileId) -> Result<Profile, StorageError> {
        self.connection
            .query_row(
                &format!("{SELECT_PROFILE} WHERE id = ?1"),
                [id.as_str()],
                StoredProfile::read,
            )
            .optional()?
            .ok_or(StorageError::ProfileNotFound)?
            .into_profile()
    }

    /// Liste les profils dans leur ordre de création.
    ///
    /// # Errors
    ///
    /// [`StorageError`] si la base échoue ou contient une valeur invalide.
    pub fn list(&self) -> Result<Vec<Profile>, StorageError> {
        let mut statement = self
            .connection
            .prepare(&format!("{SELECT_PROFILE} ORDER BY rowid"))?;
        let rows = statement.query_map([], StoredProfile::read)?;
        rows.map(|row| row?.into_profile()).collect()
    }
}

/// Ligne brute du registre, avant validation par les types du cœur.
struct StoredProfile {
    id: String,
    display_name: String,
    autonomy: String,
    capabilities: i64,
    monthly_budget: Option<i64>,
}

impl StoredProfile {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            display_name: row.get(1)?,
            autonomy: row.get(2)?,
            capabilities: row.get(3)?,
            monthly_budget: row.get(4)?,
        })
    }

    fn into_profile(self) -> Result<Profile, StorageError> {
        let bits = u8::try_from(self.capabilities).map_err(|_| StorageError::CorruptValue)?;
        let mut profile = Profile::new(
            self.id.parse().map_err(|_| StorageError::CorruptValue)?,
            self.display_name
                .parse()
                .map_err(|_| StorageError::CorruptValue)?,
        );
        profile.autonomy = self
            .autonomy
            .parse()
            .map_err(|_| StorageError::CorruptValue)?;
        profile.capabilities =
            CapabilitySet::from_bits(bits).map_err(|_| StorageError::CorruptValue)?;
        profile.monthly_budget = self.monthly_budget.map(micro_usd_from_i64).transpose()?;
        Ok(profile)
    }
}

/// Refuse un nom affiché qui se lit comme celui d'un autre profil : sur l'écran de choix et dans
/// l'avertissement de réinitialisation du PIN, un profil ne doit pas pouvoir en imiter un autre.
pub(crate) fn check_name_free(
    connection: &Connection,
    profile: &Profile,
) -> Result<(), StorageError> {
    let mut statement = connection.prepare("SELECT display_name FROM profiles WHERE id <> ?1")?;
    let names = statement.query_map([profile.id.as_str()], |row| row.get::<_, String>(0))?;
    for stored in names {
        let stored: DisplayName = stored?.parse().map_err(|_| StorageError::CorruptValue)?;
        if stored.looks_like(&profile.display_name) {
            return Err(StorageError::DisplayNameTaken);
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Profil dont le nom affiché est l'identifiant avec une majuscule (« melvyn » → « Melvyn »).
    pub(crate) fn profile(id: &str) -> Profile {
        let mut name = id.to_owned();
        name[..1].make_ascii_uppercase();
        Profile::new(
            id.parse().expect("identifiant valide"),
            name.parse().expect("nom valide"),
        )
    }

    pub(crate) fn now() -> Timestamp {
        "2026-12-17T10:00:00Z".parse().expect("instant valide")
    }

    pub(crate) fn registry_with(id: &str) -> ProfileRegistry {
        let mut registry = ProfileRegistry::open_in_memory().expect("registre ouvert");
        registry.create(&profile(id), now()).expect("profil créé");
        registry
    }

    pub(crate) const PIN: &str = "4821";

    pub(crate) fn melvyn() -> ProfileId {
        "melvyn".parse().expect("identifiant valide")
    }

    pub(crate) fn unlocked_melvyn() -> UnlockedProfile {
        UnlockedProfile::for_tests(melvyn())
    }

    pub(crate) fn registry_with_pin() -> ProfileRegistry {
        let mut registry = registry_with("melvyn");
        let unlocked = UnlockedProfile::for_tests(melvyn());
        registry.set_pin(&unlocked, PIN).expect("PIN posé");
        registry
    }

    pub(crate) fn stored_failures(registry: &ProfileRegistry) -> i64 {
        registry
            .connection
            .query_row("SELECT pin_failures FROM profiles", [], |row| row.get(0))
            .expect("échecs lus")
    }

    pub(crate) fn seed_failures(registry: &ProfileRegistry, count: i64, last: Timestamp) {
        registry
            .connection
            .execute(
                "UPDATE profiles SET pin_failures = ?1, pin_last_failure_ms = ?2",
                params![count, crate::convert::to_millis(last)],
            )
            .expect("échecs posés");
    }

    fn id(text: &str) -> ProfileId {
        text.parse().expect("identifiant valide")
    }

    #[test]
    fn should_return_created_profile_when_fetched() {
        // Arrange
        let registry = registry_with("melvyn");

        // Act
        let fetched = registry.get(&id("melvyn")).expect("profil relu");

        // Assert
        assert_eq!(fetched, profile("melvyn"));
    }

    #[test]
    fn should_reject_profile_when_name_looks_like_another() {
        // Arrange
        let mut registry = registry_with("maman");
        let imitation = Profile::new(
            "intrus".parse().expect("identifiant valide"),
            " MAMAN ".parse().expect("nom valide"),
        );

        // Act
        let result = registry.create(&imitation, now());

        // Assert
        assert!(matches!(result, Err(StorageError::DisplayNameTaken)));
        assert_eq!(registry.list().expect("liste lue").len(), 1);
    }

    #[test]
    fn should_reject_profile_when_id_already_exists() {
        // Arrange
        let mut registry = registry_with("melvyn");

        // Act
        let result = registry.create(&profile("melvyn"), now());

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileAlreadyExists)));
    }

    #[test]
    fn should_return_not_found_when_profile_missing() {
        // Arrange
        let registry = registry_with("melvyn");

        // Act
        let result = registry.get(&id("maman"));

        // Assert
        assert!(matches!(result, Err(StorageError::ProfileNotFound)));
    }

    #[test]
    fn should_list_profiles_in_creation_order() {
        // Arrange
        let mut registry = registry_with("melvyn");
        registry
            .create(&profile("maman"), now())
            .expect("profil créé");

        // Act
        let ids: Vec<String> = registry
            .list()
            .expect("liste lue")
            .into_iter()
            .map(|profile| profile.id.as_str().to_owned())
            .collect();

        // Assert
        assert_eq!(ids, ["melvyn", "maman"]);
    }

    #[test]
    fn should_refuse_unknown_capability_bit_when_written_directly() {
        // Arrange
        let registry = registry_with("melvyn");

        // Act
        let result = registry
            .connection
            .execute("UPDATE profiles SET capabilities = 128", []);

        // Assert
        assert!(result.is_err());
    }
}
