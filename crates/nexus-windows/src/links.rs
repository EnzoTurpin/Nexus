//! Ouvrir une adresse du web dans le navigateur par défaut.

use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HRESULT, HSTRING, PCWSTR};

use crate::com::{Interrupted, on_com_thread};

/// Adresse non ouverte.
#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    /// Ce n'est pas une adresse `http` ou `https` écrite sans caractère à risque.
    #[error("adresse refusée")]
    Refused,
    #[error("Windows refuse d'ouvrir l'adresse ({0})")]
    Windows(HRESULT),
    #[error("appel à Windows interrompu")]
    Interrupted,
}

impl From<windows::core::Error> for LinkError {
    fn from(error: windows::core::Error) -> Self {
        Self::Windows(error.code())
    }
}

impl From<Interrupted> for LinkError {
    fn from(Interrupted: Interrupted) -> Self {
        Self::Interrupted
    }
}

/// Ouvre `url` dans le navigateur par défaut. L'appel bloque.
///
/// # Errors
///
/// [`LinkError::Refused`] si `url` n'est pas une adresse web sûre, une autre [`LinkError`] si
/// Windows ne l'ouvre pas.
pub fn open_link(url: &str) -> Result<(), LinkError> {
    if !is_safe_web_address(url) {
        return Err(LinkError::Refused);
    }
    let url = HSTRING::from(url);
    on_com_thread(move || {
        let size = u32::try_from(size_of::<SHELLEXECUTEINFOW>()).map_err(|_| Interrupted)?;
        let mut request = SHELLEXECUTEINFOW {
            cbSize: size,
            fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpFile: PCWSTR(url.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: `request` est initialisée, sa taille est la bonne, et `url`, terminée par zéro,
        // vit pendant l'appel.
        unsafe { ShellExecuteExW(&raw mut request) }?;
        Ok(())
    })
}

/// Le navigateur reçoit l'adresse dans sa ligne de commande : ni guillemet, ni barre inverse, ni blanc, qui
/// permettraient d'y ajouter une option. Sans `http`, Windows ouvrirait un fichier ou un programme.
fn is_safe_web_address(url: &str) -> bool {
    let has_scheme = url.starts_with("https://") || url.starts_with("http://");
    has_scheme
        && url
            .chars()
            .all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\\'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_refuse_address_when_it_could_run_something_else() {
        // Arrange
        let urls = [
            r"C:\Windows\System32\calc.exe",
            "file:///C:/Windows/System32/calc.exe",
            "ms-settings:privacy",
            "https://example.com/\" --option",
            "https://example.com/a b",
            "https://example.com/é",
        ];

        // Act
        let refused = urls.map(|url| matches!(open_link(url), Err(LinkError::Refused)));

        // Assert
        assert_eq!(refused, [true; 6]);
    }

    #[test]
    fn should_accept_address_when_it_is_plain_web() {
        // Arrange
        let url = "https://fr.wikipedia.org/wiki/%C3%89t%C3%A9?a=1&b=2#c";

        // Act
        let is_safe = is_safe_web_address(url);

        // Assert
        assert!(is_safe);
    }
}
