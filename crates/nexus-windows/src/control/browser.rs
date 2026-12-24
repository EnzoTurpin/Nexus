//! Chrome et Edge (ADR-0023, D7) : adresse de la page affichée, et partie du navigateur où se trouve un
//! élément. Rien n'est déduit des textes affichés : une page peut imiter une barre d'adresse.

use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationTreeWalker, IUIAutomationValuePattern,
    UIA_DocumentControlTypeId, UIA_ValuePatternId,
};

use super::ControlError;
use super::element::with_automation;
use super::target::ControlledWindow;

/// Navigateurs dont NEXUS sait lire l'adresse.
const BROWSERS: [&str; 2] = ["chrome.exe", "msedge.exe"];

/// Noms internes de leurs contrôles, les mêmes dans toutes les langues. Ils ne comptent que hors d'une page,
/// qui peut nommer ses éléments comme elle veut.
const ADDRESS_BAR: &str = "OmniboxViewViews";
const NAVIGATION: [&str; 2] = ["BackForwardButton", "ReloadButton"];

/// Éléments lus au plus autour des pages : la barre d'outils et les onglets.
const MAX_ELEMENTS: usize = 3_000;
/// Éléments remontés au plus depuis un élément de page.
const MAX_PARENTS: usize = 400;

/// Partie du navigateur où se trouve un élément. Les adresses sont personnelles : pas de `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub enum BrowserPart {
    /// Dans une page. Adresses du cadre qui le contient, puis de ce qui l'entoure, jusqu'à la page.
    Page(Vec<String>),
    AddressBar,
    /// Page précédente, page suivante ou recharger.
    Navigation,
    /// Onglets, menus, téléchargements, extensions, boîtes de dialogue.
    Other,
}

impl ControlledWindow {
    /// Vrai si la fenêtre est celle de Chrome ou d'Edge.
    ///
    /// # Errors
    ///
    /// Refus de Windows de nommer le programme.
    pub fn is_browser(&self) -> Result<bool, ControlError> {
        let path = self.program()?.path.to_lowercase();
        Ok(path
            .rsplit('\\')
            .next()
            .is_some_and(|name| BROWSERS.contains(&name)))
    }

    /// Adresses complètes des pages affichées dans la fenêtre d'un navigateur : une d'ordinaire, plusieurs avec
    /// un écran partagé ou un volet, aucune tant qu'il ne les décrit pas. Une adresse illisible est vide.
    ///
    /// # Errors
    ///
    /// Navigateur qui ne répond pas, ou fenêtre trop chargée pour être lue en entier.
    pub fn pages(&self) -> Result<Vec<String>, ControlError> {
        let window = self.address();
        with_automation(move |automation, walker| {
            // SAFETY: objets COM vivants, lus sur le fil qui les a créés ; une fenêtre disparue est refusée.
            let root = unsafe { automation.ElementFromHandle(Self::handle_at(window))? };
            let mut pages = Vec::new();
            let mut waiting = vec![root];
            for _ in 0..MAX_ELEMENTS {
                let Some(element) = waiting.pop() else {
                    return Ok(pages);
                };
                if is_document(&element)? {
                    pages.push(address(&element));
                } else {
                    waiting.extend(children(walker, &element));
                }
            }
            Err(ControlError::Interrupted)
        })
    }
}

/// Partie du navigateur où se trouve `element`.
pub(super) fn part(
    element: &IUIAutomationElement,
    walker: &IUIAutomationTreeWalker,
) -> Result<BrowserPart, ControlError> {
    let mut pages = Vec::new();
    let mut current = element.clone();
    for _ in 0..MAX_PARENTS {
        if is_document(&current)? {
            pages.push(address(&current));
        }
        // SAFETY: objets COM vivants, lus sur le fil qui les a créés. Sans parent, Windows rend une erreur
        // sans code.
        match unsafe { walker.GetParentElement(&current) } {
            Ok(parent) => current = parent,
            Err(error) if error.code().is_ok() => {
                return if pages.is_empty() {
                    around(element, walker)
                } else {
                    Ok(BrowserPart::Page(pages))
                };
            }
            Err(error) => return Err(error.into()),
        }
    }
    // Trop profond pour être lu en entier : sans la page qui l'entoure, l'élément ne se juge pas.
    Err(ControlError::Interrupted)
}

/// Partie d'un élément qui n'est dans aucune page. Un bouton peut contenir une image, qui reçoit alors la
/// souris.
fn around(
    element: &IUIAutomationElement,
    walker: &IUIAutomationTreeWalker,
) -> Result<BrowserPart, ControlError> {
    let class = class_of(element)?;
    // SAFETY: comme `part`. Sans parent, l'élément se juge seul.
    let parent = unsafe { walker.GetParentElement(element) }
        .and_then(|parent| class_of(&parent))
        .unwrap_or_default();
    Ok(if class == ADDRESS_BAR {
        BrowserPart::AddressBar
    } else if NAVIGATION.contains(&class.as_str()) || NAVIGATION.contains(&parent.as_str()) {
        BrowserPart::Navigation
    } else {
        BrowserPart::Other
    })
}

pub(super) fn children(
    walker: &IUIAutomationTreeWalker,
    element: &IUIAutomationElement,
) -> Vec<IUIAutomationElement> {
    // SAFETY: comme `part`. Sans enfant ni voisin, Windows rend une erreur sans code.
    let first = unsafe { walker.GetFirstChildElement(element) }.ok();
    std::iter::successors(first, |child| {
        // SAFETY: comme plus haut.
        unsafe { walker.GetNextSiblingElement(child) }.ok()
    })
    .take(MAX_ELEMENTS)
    .collect()
}

fn is_document(element: &IUIAutomationElement) -> Result<bool, ControlError> {
    // SAFETY: objet COM vivant, lu sur le fil qui l'a créé.
    Ok(unsafe { element.CurrentControlType()? } == UIA_DocumentControlTypeId)
}

fn class_of(element: &IUIAutomationElement) -> windows::core::Result<String> {
    // SAFETY: comme `is_document`.
    Ok(unsafe { element.CurrentClassName()? }.to_string())
}

/// Adresse d'une page ; vide si elle ne se lit pas.
fn address(page: &IUIAutomationElement) -> String {
    // SAFETY: comme `is_document`.
    let read = unsafe {
        page.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .and_then(|value| value.CurrentValue())
    };
    match read {
        Ok(address) => address.to_string(),
        Err(error) => {
            tracing::debug!(code = %error.code(), "adresse de page illisible");
            String::new()
        }
    }
}
