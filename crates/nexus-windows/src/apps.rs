//! Applications du menu Démarrer, telles que Windows les réunit dans son dossier virtuel
//! « Applications » : programmes classiques et applications du Store.

use std::ops::ControlFlow;

use windows::Win32::Foundation::{ERROR_CANCELLED, ERROR_NOT_FOUND, PROPERTYKEY};
use windows::Win32::Storage::EnhancedStorage::{PKEY_Link_Arguments, PKEY_Link_TargetParsingPath};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2, KF_FLAG_DEFAULT,
    SEE_MASK_FLAG_NO_UI, SEE_MASK_IDLIST, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
    SHGetIDListFromObject, SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY,
    SIGDN_PARENTRELATIVEPARSING, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HRESULT, Interface as _, PWSTR, w};

/// Application listée par Windows. Ce qui est installé est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct ShellApp {
    /// Identifiant de l'application pour Windows (`AppUserModelID`).
    pub id: String,
    /// Nom affiché dans le menu Démarrer.
    pub name: String,
    pub source: ShellSource,
}

/// Origine d'une application.
#[derive(Clone, PartialEq, Eq)]
pub enum ShellSource {
    /// Raccourci classique : ce qu'il ouvre, et s'il lui passe ses propres arguments.
    Shortcut { target: String, has_arguments: bool },
    /// Application empaquetée, du Store le plus souvent, avec le nom de famille de son paquet.
    Package { family: String },
}

/// Lecture des applications impossible.
#[derive(Debug, thiserror::Error)]
pub enum AppsError {
    /// Le code seulement : l'erreur complète peut garder un objet COM du fil refermé.
    #[error("Windows refuse la liste des applications ({0})")]
    Windows(HRESULT),
    #[error("appel à Windows interrompu")]
    Interrupted,
    /// L'application n'existe plus, ou n'ouvre plus la même chose.
    #[error("application introuvable")]
    NotFound,
    /// L'appelant a annulé avant le lancement : rien n'a été ouvert.
    #[error("ouverture annulée")]
    Cancelled,
    /// L'utilisateur a refusé l'autorisation demandée par Windows.
    #[error("autorisation refusée")]
    Declined,
}

impl From<windows::core::Error> for AppsError {
    fn from(error: windows::core::Error) -> Self {
        if error.code() == ERROR_CANCELLED.to_hresult() {
            return Self::Declined;
        }
        Self::Windows(error.code())
    }
}

/// Applications installées pour l'utilisateur courant, dans l'ordre de Windows. L'appel bloque.
///
/// # Errors
///
/// [`AppsError`] si Windows refuse la liste.
pub fn installed_apps() -> Result<Vec<ShellApp>, AppsError> {
    on_com_thread(|| {
        let mut apps = Vec::new();
        for_each_app(|app, _item| {
            apps.push(app);
            ControlFlow::Continue(())
        })?;
        Ok(apps)
    })
}

/// Ouvre `app` comme un clic dans le menu Démarrer : ni fichier, ni adresse, ni argument. C'est
/// l'élément relu à l'instant qui est lancé, s'il est resté identique. L'appel bloque, et attend
/// l'utilisateur si Windows lui demande une autorisation. `is_cancelled` est lu juste avant le
/// lancement.
///
/// # Errors
///
/// [`AppsError::Cancelled`] si `is_cancelled` répond vrai,
/// [`AppsError::NotFound`] si l'application a disparu ou changé, [`AppsError::Declined`] si
/// l'utilisateur refuse l'autorisation, une autre [`AppsError`] si Windows ne la lance pas.
pub fn open_app(
    app: &ShellApp,
    is_cancelled: impl FnOnce() -> bool + Send + 'static,
) -> Result<(), AppsError> {
    let wanted = app.clone();
    on_com_thread(move || {
        let mut found = None;
        for_each_app(|app, item| {
            if app == wanted {
                found = Some(item);
                return ControlFlow::Break(());
            }
            ControlFlow::Continue(())
        })?;
        let item = found.ok_or(AppsError::NotFound)?;
        if is_cancelled() {
            return Err(AppsError::Cancelled);
        }
        launch(&item)
    })
}

/// Exécute `work` sur un fil dédié : COM y est réglé à notre convenance, sans toucher au fil de
/// l'appelant.
fn on_com_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppsError> + Send + 'static,
) -> Result<T, AppsError> {
    std::thread::spawn(move || {
        let _com = Com::start()?;
        work()
    })
    .join()
    .map_err(|_| AppsError::Interrupted)?
}

/// Lance l'élément du menu Démarrer `item`, désigné par son identifiant interne : aucun texte
/// n'est interprété comme une commande.
fn launch(item: &IShellItem) -> Result<(), AppsError> {
    let size = u32::try_from(size_of::<SHELLEXECUTEINFOW>()).map_err(|_| AppsError::Interrupted)?;
    // SAFETY: `item` est un objet COM vivant ; la liste rendue nous appartient.
    let id_list = unsafe { SHGetIDListFromObject(item) }?;
    let mut request = SHELLEXECUTEINFOW {
        cbSize: size,
        // Le fil se termine juste après : Windows doit finir le lancement avant de rendre la main.
        fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        nShow: SW_SHOWNORMAL.0,
        lpIDList: id_list.cast(),
        ..Default::default()
    };
    // SAFETY: `request` est initialisée, sa taille est la bonne, et `id_list` vit pendant l'appel.
    let launched = unsafe { ShellExecuteExW(&raw mut request) };
    // SAFETY: `id_list` vient de l'allocateur COM et n'est plus utilisée ensuite.
    unsafe { CoTaskMemFree(Some(id_list.cast_const().cast())) };
    Ok(launched?)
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

/// Donne chaque application lisible et son élément à `visit`, jusqu'à ce qu'elle dise d'arrêter.
fn for_each_app(
    mut visit: impl FnMut(ShellApp, IShellItem) -> ControlFlow<()>,
) -> windows::core::Result<()> {
    // SAFETY: COM est ouvert sur ce fil, et l'identifiant du dossier est une constante valide.
    let folder: IShellItem =
        unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) }?;
    // SAFETY: `folder` est un objet COM vivant ; le type demandé est celui de `BHID_EnumItems`.
    let items: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems) }?;
    let family_key = package_family_key()?;
    loop {
        let mut slot = [None];
        // SAFETY: `slot` a exactement la place annoncée à Windows, et vit pendant l'appel.
        unsafe { items.Next(&mut slot, None) }?;
        let [Some(item)] = slot else {
            return Ok(());
        };
        match read_app(&item, &family_key) {
            Ok(app) => {
                if visit(app, item).is_break() {
                    return Ok(());
                }
            }
            // Le code seulement : le nom d'une application dit ce que l'utilisateur installe.
            Err(error) => tracing::debug!(code = %error.code(), "application illisible ignorée"),
        }
    }
}

/// Clé du nom de famille d'un paquet, demandée à Windows par son nom documenté.
fn package_family_key() -> windows::core::Result<PROPERTYKEY> {
    let mut key = PROPERTYKEY::default();
    // SAFETY: le nom est une constante terminée par zéro, et `key` vit pendant l'appel.
    unsafe { PSGetPropertyKeyFromName(w!("System.AppUserModel.PackageFamilyName"), &raw mut key) }?;
    Ok(key)
}

fn read_app(item: &IShellItem, family_key: &PROPERTYKEY) -> windows::core::Result<ShellApp> {
    let id = display_name(item, SIGDN_PARENTRELATIVEPARSING)?;
    let name = display_name(item, SIGDN_NORMALDISPLAY)?;
    let item: IShellItem2 = item.cast()?;
    let source = match property(&item, family_key)? {
        Some(family) => ShellSource::Package { family },
        // Ni paquet ni cible : rien ne dit ce que l'entrée ouvre, elle est illisible.
        None => ShellSource::Shortcut {
            target: property(&item, &PKEY_Link_TargetParsingPath)?
                .ok_or_else(|| windows::core::Error::from(ERROR_NOT_FOUND))?,
            has_arguments: property(&item, &PKEY_Link_Arguments)?.is_some(),
        },
    };
    Ok(ShellApp { id, name, source })
}

fn display_name(item: &IShellItem, form: SIGDN) -> windows::core::Result<String> {
    // SAFETY: `item` est un objet COM vivant ; la chaîne rendue nous appartient.
    let text = unsafe { item.GetDisplayName(form) }?;
    take_string(text)
}

/// Propriété `key` de l'application, ou rien si elle est absente ou vide. Tout autre échec est
/// propagé : une propriété illisible ne passe pas pour une propriété absente.
fn property(item: &IShellItem2, key: &PROPERTYKEY) -> windows::core::Result<Option<String>> {
    // SAFETY: `item` est un objet COM vivant et `key` une clé valide ; la chaîne rendue nous
    // appartient.
    match unsafe { item.GetString(key) } {
        Ok(text) => Ok(Some(take_string(text)?).filter(|text| !text.is_empty())),
        Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => Ok(None),
        Err(error) => Err(error),
    }
}

/// Copie une chaîne allouée par le Shell, puis la libère. Un pointeur nul vaut une chaîne vide.
fn take_string(text: PWSTR) -> windows::core::Result<String> {
    if text.is_null() {
        return Ok(String::new());
    }
    // SAFETY: `text` n'est pas nul, et le Shell rend une chaîne terminée par zéro ; elle est
    // libérée après la copie.
    let copied = unsafe { text.to_string() };
    // SAFETY: `text` vient de l'allocateur COM et n'est plus utilisée ensuite.
    unsafe { CoTaskMemFree(Some(text.as_ptr().cast_const().cast())) };
    Ok(copied?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_list_named_apps_when_windows_asked() {
        // Act
        let apps = installed_apps().expect("applications lues");

        // Assert
        assert!(!apps.is_empty());
        assert!(
            apps.iter()
                .all(|app| !app.id.is_empty() && !app.name.is_empty())
        );
    }

    #[test]
    fn should_launch_nothing_when_app_unknown() {
        // Arrange
        let unknown = ShellApp {
            id: "nexus.test.absente".to_owned(),
            name: "Absente".to_owned(),
            source: ShellSource::Package {
                family: "nexus.test".to_owned(),
            },
        };

        // Act
        let opened = open_app(&unknown, || false);

        // Assert
        assert!(matches!(opened, Err(AppsError::NotFound)));
    }

    #[test]
    fn should_launch_nothing_when_cancelled_before_launch() {
        // Arrange
        let app = installed_apps().expect("applications lues").remove(0);

        // Act
        let opened = open_app(&app, || true);

        // Assert
        assert!(matches!(opened, Err(AppsError::Cancelled)));
    }
}
