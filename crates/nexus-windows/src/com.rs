//! COM sur un fil dédié : il y est réglé à notre convenance, sans toucher au fil de l'appelant.

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

/// Le fil dédié s'est arrêté sans rendre de résultat.
pub(crate) struct Interrupted;

/// Exécute `work` sur un fil dédié où COM est ouvert, et attend sa fin.
pub(crate) fn on_com_thread<T, E>(
    work: impl FnOnce() -> Result<T, E> + Send + 'static,
) -> Result<T, E>
where
    T: Send + 'static,
    E: From<windows::core::Error> + From<Interrupted> + Send + 'static,
{
    std::thread::spawn(move || {
        let _com = Com::start()?;
        work()
    })
    .join()
    .map_err(|_| Interrupted)?
}

/// COM ouvert sur le fil courant, refermé à la fin.
struct Com;

impl Com {
    fn start() -> windows::core::Result<Self> {
        // SAFETY: appel sans pointeur ; `Drop` l'équilibre sur le même fil, seulement après un
        // succès.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: équilibre le `CoInitializeEx` réussi de `start`, sur le même fil ; les objets COM
        // du fil sont déjà libérés.
        unsafe { CoUninitialize() };
    }
}
