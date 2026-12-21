//! Notifications Windows par WinRT. Chacune porte son profil comme groupe : NEXUS efface
//! celles d'un profil quand il se verrouille, pour que le texte d'un rappel ne reste pas
//! lisible dans le centre de notifications.

use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use windows::core::{HSTRING, Result};

/// Gabarit fixe : les textes sont posés comme nœuds de texte, jamais assemblés dans le XML.
const TEMPLATE: &str = "<toast><visual><binding template=\"ToastGeneric\">\
    <text/><text/><text/></binding></visual></toast>";

/// Identifiant d'application de PowerShell, sous lequel Windows accepte les notifications d'un
/// exécutable non installé (développement).
const POWERSHELL_APP_ID: &str =
    "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe";

/// Envoie et efface les notifications d'une application.
pub struct Toaster {
    app_id: HSTRING,
}

impl Toaster {
    /// Notifications sous `identifier`, l'identifiant de l'application installée, ou sous celui
    /// de PowerShell quand `installed` est faux.
    pub fn new(identifier: &str, installed: bool) -> Self {
        let app_id = if installed {
            identifier
        } else {
            POWERSHELL_APP_ID
        };
        Self {
            app_id: HSTRING::from(app_id),
        }
    }

    /// Affiche `lines` (titre puis deux lignes), dans le groupe `group`, avec l'étiquette `tag`.
    ///
    /// # Errors
    ///
    /// Erreur WinRT si Windows refuse la notification.
    pub fn show(&self, lines: [&str; 3], group: &str, tag: &str) -> Result<()> {
        let xml = XmlDocument::new()?;
        xml.LoadXml(&HSTRING::from(TEMPLATE))?;
        let texts = xml.GetElementsByTagName(&HSTRING::from("text"))?;
        for (index, line) in (0_u32..).zip(lines) {
            texts
                .Item(index)?
                .AppendChild(&xml.CreateTextNode(&HSTRING::from(line))?)?;
        }
        let toast = ToastNotification::CreateToastNotification(&xml)?;
        toast.SetGroup(&HSTRING::from(group))?;
        toast.SetTag(&HSTRING::from(tag))?;
        // Après un arrêt forcé, un redémarrage de Windows efface au moins la notification.
        toast.SetExpiresOnReboot(true)?;
        ToastNotificationManager::CreateToastNotifierWithId(&self.app_id)?.Show(&toast)
    }

    /// Efface les notifications du groupe `group`, affichées ou gardées par Windows.
    ///
    /// # Errors
    ///
    /// Erreur WinRT si Windows refuse l'effacement.
    pub fn clear_group(&self, group: &str) -> Result<()> {
        ToastNotificationManager::History()?.RemoveGroupWithId(&HSTRING::from(group), &self.app_id)
    }

    /// Efface toutes les notifications de l'application.
    ///
    /// # Errors
    ///
    /// Erreur WinRT si Windows refuse l'effacement.
    pub fn clear_all(&self) -> Result<()> {
        ToastNotificationManager::History()?.ClearWithId(&self.app_id)
    }
}
