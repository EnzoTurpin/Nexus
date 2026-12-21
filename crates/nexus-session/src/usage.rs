//! Consommation du mois du profil actif (décision D9, ADR-0012).

use std::sync::Arc;

use nexus_core::BillingMonth;

use crate::core::{AppCore, blocking, lock};
use crate::error::SessionError;
use crate::ipc::MonthlyUsageDto;

impl AppCore {
    /// Dépense du mois de facturation en cours et budget du profil actif, tel que l'agent
    /// l'applique.
    ///
    /// # Errors
    ///
    /// [`SessionError::NoActiveProfile`] sans profil déverrouillé, ou stockage en échec.
    pub async fn monthly_usage(&self) -> Result<MonthlyUsageDto, SessionError> {
        let session = self.active().await?;
        let month = BillingMonth::containing(self.clock.now());
        let budget = session.settings.borrow().monthly_budget;
        let store = Arc::clone(&session.store);
        blocking(move || {
            let store = lock(&store)?;
            // Un verrouillage a pu fermer la session depuis qu'elle a été prise : rien n'est lu.
            if session.is_closed()? {
                return Err(SessionError::NoActiveProfile);
            }
            let spent = store.monthly_spend(month)?;
            Ok(MonthlyUsageDto::new(month, spent, budget))
        })
        .await
    }
}
