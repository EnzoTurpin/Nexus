//! Programme d'une fenêtre, et ses droits.

use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_SUCCESS, HANDLE};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
    TOKEN_QUERY, TokenIntegrityLevel,
};
use windows::Win32::Storage::Packaging::Appx::GetPackageFamilyName;
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{Owned, PWSTR};

use super::ControlError;

/// Niveau de droits d'un programme lancé en administrateur.
const HIGH_INTEGRITY: u32 = 0x3000;

/// Ce qui permet de reconnaître une application choisie par le profil.
#[derive(Clone, PartialEq, Eq)]
pub struct Program {
    /// Chemin complet du programme.
    pub path: String,
    /// Nom de famille du paquet, pour une application du Store.
    pub family: Option<String>,
}

/// Processus ouvert : tant qu'il l'est, son numéro ne peut pas servir à un autre.
pub(super) struct Process(Owned<HANDLE>);

// SAFETY: un descripteur de processus appartient au programme entier, pas au fil qui l'a ouvert, et
// n'est ici que lu.
unsafe impl Send for Process {}
// SAFETY: comme pour `Send`.
unsafe impl Sync for Process {}

impl Process {
    pub(super) fn open(id: u32) -> Result<Self, ControlError> {
        // SAFETY: aucun pointeur ; le descripteur rendu n'appartient qu'à `Owned`, qui le ferme.
        let handle =
            unsafe { Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id)?) };
        Ok(Self(handle))
    }

    /// Vrai si le programme est lancé en administrateur, ou a plus de droits que NEXUS : Windows ignorerait
    /// alors nos clics sans le dire.
    pub(super) fn is_elevated(&self) -> Result<bool, ControlError> {
        // SAFETY: rend un pseudo-descripteur constant, à ne pas fermer.
        let ours = integrity(unsafe { GetCurrentProcess() })?;
        let theirs = integrity(*self.0)?;
        Ok(theirs > ours || theirs >= HIGH_INTEGRITY)
    }

    pub(super) fn program(&self) -> Result<Program, ControlError> {
        Ok(Program {
            path: self.path()?,
            family: self.family()?,
        })
    }

    fn path(&self) -> Result<String, ControlError> {
        let mut buffer = vec![0_u16; 32_768];
        let mut length = u32::try_from(buffer.len()).map_err(|_| ControlError::Unsupported)?;
        // SAFETY: `length` annonce la taille du tampon ; les deux vivent pendant l'appel.
        unsafe {
            QueryFullProcessImageNameW(
                *self.0,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &raw mut length,
            )
        }?;
        Ok(text(&buffer, length))
    }

    fn family(&self) -> Result<Option<String>, ControlError> {
        let mut buffer = [0_u16; 256];
        let mut length = 256_u32;
        // SAFETY: `length` annonce la taille du tampon ; les deux vivent pendant l'appel.
        let code = unsafe {
            GetPackageFamilyName(*self.0, &raw mut length, Some(PWSTR(buffer.as_mut_ptr())))
        };
        match code {
            // La longueur compte le zéro final.
            ERROR_SUCCESS => Ok(Some(text(&buffer, length.saturating_sub(1)))),
            APPMODEL_ERROR_NO_PACKAGE => Ok(None),
            code => Err(ControlError::Windows(code.to_hresult())),
        }
    }
}

fn text(buffer: &[u16], length: u32) -> String {
    let length = usize::try_from(length).unwrap_or(0);
    String::from_utf16_lossy(buffer.get(..length).unwrap_or_default())
}

/// Niveau de droits d'un processus : plus il est haut, plus il en a.
fn integrity(process: HANDLE) -> Result<u32, ControlError> {
    let mut token = HANDLE::default();
    // SAFETY: `token` est une variable locale vivante pendant l'appel.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &raw mut token) }?;
    // SAFETY: le jeton vient d'être ouvert et n'appartient qu'à `Owned`, qui le ferme.
    let token = unsafe { Owned::new(token) };
    // Des mots de 8 octets : la structure lue contient un pointeur et doit être alignée.
    let mut buffer = [0_u64; 16];
    let mut written = 0_u32;
    // SAFETY: la taille annoncée est celle du tampon ; les deux vivent pendant l'appel.
    unsafe {
        GetTokenInformation(
            *token,
            TokenIntegrityLevel,
            Some(buffer.as_mut_ptr().cast()),
            u32::try_from(size_of_val(&buffer)).map_err(|_| ControlError::Unsupported)?,
            &raw mut written,
        )
    }?;
    // SAFETY: Windows a rempli le tampon, aligné, avec cette structure ; son identifiant pointe dans le
    // même tampon, et son dernier élément existe toujours pour un niveau d'intégrité.
    unsafe {
        let label = &*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>();
        let count = *GetSidSubAuthorityCount(label.Label.Sid);
        Ok(*GetSidSubAuthority(
            label.Label.Sid,
            u32::from(count).saturating_sub(1),
        ))
    }
}
