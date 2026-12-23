//! Présence de l'utilisateur devant sa session Windows.

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTS_SESSIONSTATE_UNLOCK, WTSFreeMemory, WTSINFOEXW,
    WTSQuerySessionInformationW, WTSSessionInfoEx,
};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS, GetUserObjectInformationW, HDESK,
    OpenInputDesktop, UOI_NAME,
};
use windows_core::PWSTR;

/// Bureau de l'utilisateur ; la saisie du mot de passe et la demande d'élévation ont le leur.
const USER_DESKTOP: &str = "Default";

/// Taille du tampon du nom d'un bureau, en unités UTF-16 puis en octets.
const NAME_UNITS: usize = 64;
const NAME_BYTES: u32 = 128;

/// Vrai quand personne n'est devant le bureau de l'utilisateur : Windows verrouillé, écran de veille
/// protégé ou demande d'élévation. Dans le doute aussi : ce que Windows cache compte comme absent.
#[must_use]
pub fn is_away() -> bool {
    !is_unlocked() || input_desktop_name().is_none_or(|name| name != USER_DESKTOP)
}

/// Vrai si Windows dit la session déverrouillée. Le nom du bureau ne suffit pas : l'image de l'écran
/// de verrouillage, avant toute touche, peut s'afficher sur le bureau de l'utilisateur.
fn is_unlocked() -> bool {
    let mut buffer = PWSTR::null();
    let mut bytes = 0_u32;
    // SAFETY: les deux pointeurs visent des variables locales vivantes pendant l'appel ; sans serveur,
    // la question porte sur ce PC.
    let asked = unsafe {
        WTSQuerySessionInformationW(
            None,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &raw mut buffer,
            &raw mut bytes,
        )
    };
    if let Err(error) = asked {
        tracing::debug!(code = %error.code(), "verrouillage de Windows inconnu");
        return false;
    }
    let complete = usize::try_from(bytes).is_ok_and(|bytes| bytes >= size_of::<WTSINFOEXW>());
    let unlocked = complete && !buffer.is_null() && {
        // SAFETY: Windows a rempli au moins la taille de la structure, vérifiée ci-dessus ; la lecture
        // n'exige pas d'alignement.
        let info = unsafe { buffer.0.cast::<WTSINFOEXW>().read_unaligned() };
        // SAFETY: au niveau 1, l'union contient cette variante, faite d'entiers seulement.
        info.Level == 1
            && u32::try_from(unsafe { info.Data.WTSInfoExLevel1.SessionFlags })
                == Ok(WTS_SESSIONSTATE_UNLOCK)
    };
    // SAFETY: le tampon vient de `WTSQuerySessionInformationW`, n'est libéré qu'ici et n'est plus lu.
    unsafe { WTSFreeMemory(buffer.0.cast()) };
    unlocked
}

/// Bureau ouvert, refermé à l'abandon.
struct Desktop(HDESK);

impl Drop for Desktop {
    fn drop(&mut self) {
        // SAFETY: le bureau vient d'`OpenInputDesktop`, n'est fermé qu'ici, et n'est celui d'aucun fil.
        if let Err(error) = unsafe { CloseDesktop(self.0) } {
            tracing::debug!(code = %error.code(), "bureau non refermé");
        }
    }
}

/// Nom du bureau qui reçoit le clavier ; rien si Windows en refuse l'accès.
fn input_desktop_name() -> Option<String> {
    match read_desktop_name() {
        Ok(name) => {
            let end = name.iter().position(|unit| *unit == 0)?;
            Some(String::from_utf16_lossy(name.get(..end)?))
        }
        Err(error) => {
            tracing::debug!(code = %error.code(), "bureau actif inconnu");
            None
        }
    }
}

fn read_desktop_name() -> windows_core::Result<[u16; NAME_UNITS]> {
    // SAFETY: aucun pointeur n'est passé ; l'échec est rendu comme une erreur.
    let desktop =
        Desktop(unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) }?);
    let mut name = [0_u16; NAME_UNITS];
    // SAFETY: le tampon est écrit au plus sur la taille annoncée, et vit pendant tout l'appel ; le
    // bureau est ouvert.
    unsafe {
        GetUserObjectInformationW(
            HANDLE(desktop.0.0),
            UOI_NAME,
            Some(name.as_mut_ptr().cast()),
            NAME_BYTES,
            None,
        )
    }?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "demande une session Windows ouverte et déverrouillée"]
    fn should_report_present_when_session_is_unlocked() {
        // Act
        let away = is_away();

        // Assert
        assert!(!away);
    }
}
