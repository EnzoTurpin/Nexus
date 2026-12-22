//! Corbeille de Windows. L'opération s'annule d'elle-même si l'élément ne peut pas y aller (disque
//! sans corbeille, corbeille désactivée, élément trop gros). Si Windows supprime quand même, l'appel
//! échoue avec [`RecycleError::Deleted`] : une suppression ne passe jamais pour une réussite.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use windows::Win32::Foundation::E_ABORT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    FOF_NO_CONNECTED_ELEMENTS, FOF_NO_UI, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FileOperation,
    IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem,
    SHCreateItemFromParsingName, TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows::core::{Error, HRESULT, PCWSTR, Ref, Result as WindowsResult, implement};

use crate::com::{Interrupted, on_com_thread};

/// Mise à la corbeille impossible. L'élément est resté en place, sauf pour [`Self::Deleted`].
#[derive(Debug, thiserror::Error)]
pub enum RecycleError {
    /// Il aurait été supprimé pour de bon.
    #[error("l'élément ne peut pas aller à la corbeille")]
    NoRecycleBin,
    /// Windows l'a supprimé pour de bon malgré la demande.
    #[error("Windows a supprimé l'élément sans passer par la corbeille")]
    Deleted,
    /// L'appelant a annulé avant de commencer.
    #[error("mise à la corbeille annulée")]
    Cancelled,
    /// Le code seulement : l'erreur complète peut garder un objet COM du fil refermé.
    #[error("Windows refuse la mise à la corbeille ({0})")]
    Windows(HRESULT),
    #[error("appel à Windows interrompu")]
    Interrupted,
}

impl From<Error> for RecycleError {
    fn from(error: Error) -> Self {
        Self::Windows(error.code())
    }
}

impl From<Interrupted> for RecycleError {
    fn from(Interrupted: Interrupted) -> Self {
        Self::Interrupted
    }
}

/// Met `path` (`C:\…`, sans préfixe `\\?\`) à la corbeille, avec son contenu si c'est un dossier.
/// L'appel bloque et n'affiche rien. `is_cancelled` est lu juste avant.
///
/// # Errors
///
/// [`RecycleError`] ; l'élément est resté en place, sauf pour [`RecycleError::Deleted`].
pub fn recycle(
    path: &str,
    is_cancelled: impl FnOnce() -> bool + Send + 'static,
) -> Result<(), RecycleError> {
    let path: Vec<u16> = OsStr::new(path).encode_wide().chain([0]).collect();
    on_com_thread(move || {
        // SAFETY: `path` finit par zéro et vit pendant l'appel ; COM est ouvert sur ce fil.
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None) }?;
        if is_cancelled() {
            return Err(RecycleError::Cancelled);
        }
        recycle_item(&item)
    })
}

fn recycle_item(item: &IShellItem) -> Result<(), RecycleError> {
    let seen = Arc::new(Seen::default());
    let guard: IFileOperationProgressSink = OnlyRecycle(Arc::clone(&seen)).into();
    // SAFETY: COM est ouvert sur ce fil, et la classe demandée est celle de l'interface.
    let operation: IFileOperation =
        unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER) }?;
    // `NOCONNECTEDELEMENTS` : une page web enregistrée n'emporte pas son dossier d'images, que
    // l'utilisateur n'a pas vu dans la demande.
    let flags = FOF_NO_UI | FOF_NO_CONNECTED_ELEMENTS | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE;
    // SAFETY: `operation`, `item` et `guard` sont des objets COM vivants, sur le fil qui les a créés.
    let done = unsafe {
        operation.SetOperationFlags(flags)?;
        operation.DeleteItem(item, &guard)?;
        operation.PerformOperations()
    };
    seen.verdict()?;
    done?;
    // SAFETY: `operation` est un objet COM vivant.
    let is_aborted = unsafe { operation.GetAnyOperationsAborted() }?.as_bool();
    if is_aborted {
        return Err(RecycleError::Windows(E_ABORT));
    }
    Ok(())
}

/// Ce que Windows a annoncé pendant l'opération.
#[derive(Default)]
struct Seen {
    refused: AtomicBool,
    deleted: AtomicBool,
    /// Code du dernier échec ; zéro sans échec.
    failure: AtomicI32,
}

impl Seen {
    fn verdict(&self) -> Result<(), RecycleError> {
        if self.deleted.load(Ordering::Relaxed) {
            return Err(RecycleError::Deleted);
        }
        if self.refused.load(Ordering::Relaxed) {
            return Err(RecycleError::NoRecycleBin);
        }
        match self.failure.load(Ordering::Relaxed) {
            0 => Ok(()),
            code => Err(RecycleError::Windows(HRESULT(code))),
        }
    }
}

/// Refuse toute suppression que Windows ne ferait pas passer par la corbeille.
#[implement(IFileOperationProgressSink)]
struct OnlyRecycle(Arc<Seen>);

impl OnlyRecycle_Impl {
    fn refuse(&self) -> WindowsResult<()> {
        self.0.refused.store(true, Ordering::Relaxed);
        Err(Error::from_hresult(E_ABORT))
    }
}

// Seule la suppression est demandée : toute autre opération serait une surprise, donc refusée.
impl IFileOperationProgressSink_Impl for OnlyRecycle_Impl {
    fn PreDeleteItem(&self, flags: u32, _item: Ref<IShellItem>) -> WindowsResult<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0.cast_unsigned() == 0 {
            return self.refuse();
        }
        Ok(())
    }

    fn PostDeleteItem(
        &self,
        _flags: u32,
        _item: Ref<IShellItem>,
        result: HRESULT,
        recycled: Ref<IShellItem>,
    ) -> WindowsResult<()> {
        if result.is_err() {
            self.0.failure.store(result.0, Ordering::Relaxed);
        } else if recycled.is_none() {
            self.0.deleted.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    fn StartOperations(&self) -> WindowsResult<()> {
        Ok(())
    }

    fn FinishOperations(&self, _result: HRESULT) -> WindowsResult<()> {
        Ok(())
    }

    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> WindowsResult<()> {
        self.refuse()
    }

    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> WindowsResult<()> {
        Ok(())
    }

    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> WindowsResult<()> {
        self.refuse()
    }

    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> WindowsResult<()> {
        Ok(())
    }

    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> WindowsResult<()> {
        self.refuse()
    }

    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> WindowsResult<()> {
        Ok(())
    }

    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> WindowsResult<()> {
        self.refuse()
    }

    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> WindowsResult<()> {
        Ok(())
    }

    fn UpdateProgress(&self, _total: u32, _done: u32) -> WindowsResult<()> {
        Ok(())
    }

    fn ResetTimer(&self) -> WindowsResult<()> {
        Ok(())
    }

    fn PauseTimer(&self) -> WindowsResult<()> {
        Ok(())
    }

    fn ResumeTimer(&self) -> WindowsResult<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn should_keep_file_when_cancelled() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let file = dir.path().join("a.txt");
        fs::write(&file, "a").expect("fichier écrit");

        // Act
        let recycled = recycle(file.to_str().expect("chemin"), || true);

        // Assert
        assert!(matches!(recycled, Err(RecycleError::Cancelled)));
        assert!(file.is_file());
    }

    #[test]
    fn should_fail_when_file_is_missing() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let file = dir.path().join("absent.txt");

        // Act
        let recycled = recycle(file.to_str().expect("chemin"), || false);

        // Assert
        assert!(matches!(recycled, Err(RecycleError::Windows(_))));
    }

    #[test]
    fn should_refuse_deletion_when_windows_would_not_recycle() {
        // Arrange
        let seen = Arc::new(Seen::default());
        let guard: IFileOperationProgressSink = OnlyRecycle(Arc::clone(&seen)).into();

        // Act
        // SAFETY: `guard` est un objet COM vivant, et l'élément absent est permis.
        let allowed = unsafe { guard.PreDeleteItem(0, None) };

        // Assert
        assert!(allowed.is_err());
        assert!(matches!(seen.verdict(), Err(RecycleError::NoRecycleBin)));
    }

    /// Verdict après que Windows a annoncé `result`, sans élément dans la corbeille.
    fn verdict_after(result: HRESULT) -> Result<(), RecycleError> {
        let seen = Arc::new(Seen::default());
        let guard: IFileOperationProgressSink = OnlyRecycle(Arc::clone(&seen)).into();
        // SAFETY: `guard` est un objet COM vivant, et les éléments absents sont permis.
        unsafe { guard.PostDeleteItem(0, None, result, None) }.expect("annonce reçue");
        seen.verdict()
    }

    #[test]
    fn should_report_deletion_when_nothing_reached_the_bin() {
        // Arrange
        let success = HRESULT(0);

        // Act
        let verdict = verdict_after(success);

        // Assert
        assert!(matches!(verdict, Err(RecycleError::Deleted)));
    }

    #[test]
    fn should_report_failure_when_windows_announces_one() {
        // Arrange
        let failure = E_ABORT;

        // Act
        let verdict = verdict_after(failure);

        // Assert
        assert!(matches!(verdict, Err(RecycleError::Windows(E_ABORT))));
    }

    #[test]
    #[ignore = "laisse un fichier dans la vraie corbeille"]
    fn should_remove_file_from_folder_when_recycled() {
        // Arrange
        let dir = tempfile::tempdir().expect("dossier temporaire");
        let file = dir.path().join("nexus-essai-corbeille.txt");
        fs::write(&file, "a").expect("fichier écrit");

        // Act
        let recycled = recycle(file.to_str().expect("chemin"), || false);

        // Assert
        assert!(recycled.is_ok());
        assert!(!file.exists());
    }
}
