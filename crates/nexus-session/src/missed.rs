//! Rappels manqués (ADR-0016, D7) : une notification groupée par profil, sans aucun texte, puis
//! la liste montrée dans NEXUS à l'ouverture du profil, jusqu'à ce que l'utilisateur dise
//! l'avoir vue.

use std::sync::Arc;

use nexus_core::ProfileId;
use nexus_storage::{ProfileStore, ReminderId};

use crate::core::{AppCore, Session, blocking, lock};
use crate::error::SessionError;
use crate::ipc::MissedRemindersDto;
use crate::notice::{Notice, NoticeTag, Notifier};
use crate::scheduler::show;

/// Rappels manqués montrés à la fois ; les suivants viennent une fois ceux-ci vus.
pub const MISSED_LIMIT: u32 = 20;

impl AppCore {
    /// Les rappels manqués du profil ouvert que l'utilisateur n'a pas encore vus.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil déverrouillé, ou stockage en échec.
    pub async fn missed_reminders(&self) -> Result<MissedRemindersDto, SessionError> {
        with_store(self.active().await?, |store| read_missed(store)).await
    }

    /// Note vus les rappels manqués `ids` de `profile`, puis rend ceux qui restent. Au-delà de
    /// [`MISSED_LIMIT`], les identifiants sont ignorés : l'interface n'en montre jamais plus, et
    /// un rappel ignoré reste dans la liste rendue.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] si `profile` n'est pas le profil ouvert : les
    /// identifiants se répètent d'un profil à l'autre. Sinon, stockage en échec.
    pub async fn acknowledge_missed_reminders(
        &self,
        profile: &str,
        ids: Vec<i64>,
    ) -> Result<MissedRemindersDto, SessionError> {
        let now = self.clock.now();
        let ids: Vec<ReminderId> = ids
            .into_iter()
            .take(MISSED_LIMIT as usize)
            .map(ReminderId::from_raw)
            .collect();
        let session = self.active().await?;
        if session.profile.as_str() != profile {
            return Err(SessionError::NoActiveProfile);
        }
        with_store(session, move |store| {
            store.mark_missed_seen(&ids, now)?;
            read_missed(store)
        })
        .await
    }

    /// Au lancement, avant le premier réveil : une sonnerie interrompue par un arrêt brutal est
    /// manquée, et annoncée comme telle.
    pub(crate) async fn announce_interrupted(
        &self,
        notifier: &Arc<dyn Notifier>,
    ) -> Result<(), SessionError> {
        let _alarms = self.alarm_lock.lock().await;
        let now = self.clock.now();
        let profiles = self
            .with_registry(move |registry| Ok(registry.fail_interrupted_alarms(now)?))
            .await?;
        for profile in profiles {
            self.notify_missed(&profile, None, notifier).await?;
        }
        Ok(())
    }

    /// Annonce combien de rappels `profile` a manqués, sans aucun texte même s'il est ouvert. Pour
    /// le profil ouvert, le nombre couvre tous ceux qu'il n'a pas vus ; pour un profil verrouillé,
    /// dont la base est fermée, ceux manqués depuis sa dernière ouverture. La notification
    /// remplace la précédente.
    pub(crate) async fn notify_missed(
        &self,
        profile: &ProfileId,
        open: Option<&Arc<Session>>,
        notifier: &Arc<dyn Notifier>,
    ) -> Result<(), SessionError> {
        let id = profile.clone();
        let (name, noted) = self
            .with_registry(move |registry| {
                Ok((registry.get(&id)?.display_name, registry.missed_count(&id)?))
            })
            .await?;
        let count = match open {
            Some(session) => {
                let store = Arc::clone(&session.store);
                blocking(move || Ok(lock(&store)?.unseen_missed_count()?)).await?
            }
            None => noted,
        };
        let notice = Notice::Missed {
            name: name.as_str().to_owned(),
            count,
        };
        // Un refus de Windows est journalisé par `show` ; la liste reste montrée dans NEXUS.
        show(notifier, notice, NoticeTag::missed(profile)).await?;
        Ok(())
    }
}

/// Travaille sur la base de `session`, si elle est encore ouverte.
async fn with_store<T: Send + 'static>(
    session: Arc<Session>,
    work: impl FnOnce(&mut ProfileStore) -> Result<T, SessionError> + Send + 'static,
) -> Result<T, SessionError> {
    blocking(move || {
        let mut store = lock(&session.store)?;
        // Un verrouillage a pu fermer la session depuis qu'elle a été prise.
        if session.is_closed()? {
            return Err(SessionError::NoActiveProfile);
        }
        work(&mut store)
    })
    .await
}

fn read_missed(store: &ProfileStore) -> Result<MissedRemindersDto, SessionError> {
    let reminders = store.unseen_missed_reminders(MISSED_LIMIT)?;
    Ok(MissedRemindersDto {
        total: store.unseen_missed_count()?,
        reminders: reminders.into_iter().map(Into::into).collect(),
    })
}
