//! Routines du profil ouvert (ADR-0025). L'interface demande lesquelles sont dues et les lance comme un
//! message : l'arrêt d'urgence et les demandes d'accord marchent pareil. Une échéance ne se prend qu'une
//! fois.

use std::sync::Arc;

use nexus_storage::RoutineId;
use secrecy::SecretString;

use crate::broker::EventSink;
use crate::core::{AppCore, Session, with_store};
use crate::error::SessionError;
use crate::ipc::{RoutineDto, RoutineInput, TurnOutcomeDto};
use crate::notice::{Notice, NoticeTag};
use crate::scheduler::show;
use crate::turn::Asked;

/// Nombre maximal de routines par profil.
const MAX_ROUTINES: usize = 10;

impl AppCore {
    /// Routines du profil ouvert, avec ce qui attend.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil déverrouillé, ou stockage en échec.
    pub async fn routines(&self) -> Result<Vec<RoutineDto>, SessionError> {
        self.routines_of(self.active().await?).await
    }

    /// Ajoute une routine, PIN redemandé : elle dépensera sans demander. Une saisie refusée ne coûte
    /// pas d'essai de PIN.
    ///
    /// # Errors
    ///
    /// [`SessionError::InvalidRoutine`], [`SessionError::TooManyRoutines`], PIN refusé ou
    /// verrouillé, ou stockage en échec.
    pub async fn add_routine(
        &self,
        pin: Option<SecretString>,
        routine: RoutineInput,
    ) -> Result<Vec<RoutineDto>, SessionError> {
        let session = self.active().await?;
        let draft = routine.validated()?;
        if self.routines_of(Arc::clone(&session)).await?.len() >= MAX_ROUTINES {
            return Err(SessionError::TooManyRoutines);
        }
        let proof = self.unlock_again(&session.profile, pin).await?;
        let now = self.clock.now();
        with_store(Arc::clone(&session), move |store| {
            Ok(store.add_routine(&proof, &draft, now)?)
        })
        .await?;
        tracing::info!("routine ajoutée");
        self.routines_of(session).await
    }

    /// Suspend ou reprend la routine `id`.
    ///
    /// # Errors
    ///
    /// Routine introuvable, pas de profil ouvert ou stockage en échec.
    pub async fn set_routine_active(
        &self,
        id: i64,
        active: bool,
    ) -> Result<Vec<RoutineDto>, SessionError> {
        let session = self.active().await?;
        let now = self.clock.now();
        with_store(Arc::clone(&session), move |store| {
            Ok(store.set_routine_active(RoutineId::from_raw(id), active, now)?)
        })
        .await?;
        self.routines_of(session).await
    }

    /// Supprime la routine `id`.
    ///
    /// # Errors
    ///
    /// Routine introuvable, pas de profil ouvert ou stockage en échec.
    pub async fn delete_routine(&self, id: i64) -> Result<Vec<RoutineDto>, SessionError> {
        let session = self.active().await?;
        with_store(Arc::clone(&session), move |store| {
            Ok(store.delete_routine(RoutineId::from_raw(id))?)
        })
        .await?;
        self.routines_of(session).await
    }

    /// Écarte les échéances manquées des routines `ids`, celles que l'utilisateur a vues.
    ///
    /// # Errors
    ///
    /// Pas de profil ouvert ou stockage en échec.
    pub async fn dismiss_routines(&self, ids: Vec<i64>) -> Result<Vec<RoutineDto>, SessionError> {
        let session = self.active().await?;
        let now = self.clock.now();
        with_store(Arc::clone(&session), move |store| {
            for id in ids {
                store.claim_routine(RoutineId::from_raw(id), now)?;
            }
            Ok(())
        })
        .await?;
        self.routines_of(session).await
    }

    /// Exécute la routine `id` dont l'heure est passée, et prévient quand elle a fini.
    ///
    /// # Errors
    ///
    /// [`SessionError::TurnInProgress`] si NEXUS répond déjà : l'échéance attend. Une fois prise,
    /// [`SessionError::RoutineNotDue`] à la seconde demande, et les erreurs de
    /// [`AppCore::send_message`].
    pub async fn run_routine(
        &self,
        id: i64,
        sink: EventSink,
    ) -> Result<TurnOutcomeDto, SessionError> {
        let session = self.active().await?;
        let id = RoutineId::from_raw(id);
        let outcome = self.lead(&session, Asked::Routine(id), sink).await?;
        if outcome != TurnOutcomeDto::Cancelled {
            self.announce_routine(&session, id).await;
        }
        Ok(outcome)
    }

    /// La notification ne dit rien de la réponse. Un refus de Windows ne fait pas échouer la routine.
    async fn announce_routine(&self, session: &Session, id: RoutineId) {
        let Some(notifier) = self.notifier.get() else {
            return;
        };
        let tag = NoticeTag::routine(&session.profile, id);
        if let Err(error) = show(notifier, Notice::RoutineDone, tag).await {
            tracing::warn!(%error, "fin d'une routine non annoncée");
        }
    }

    async fn routines_of(&self, session: Arc<Session>) -> Result<Vec<RoutineDto>, SessionError> {
        let now = self.clock.now();
        with_store(session, move |store| {
            let routines = store.routines()?;
            Ok(routines
                .into_iter()
                .map(|routine| RoutineDto::at(routine, now))
                .collect())
        })
        .await
    }
}
