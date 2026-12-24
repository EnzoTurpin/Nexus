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
const WINDOW: &str = "BrowserRootView";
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
                    waiting.extend(children(walker, &element)?);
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
    let mut classes = Vec::new();
    let mut current = Some(element.clone());
    for _ in 0..MAX_PARENTS {
        let Some(place) = current else {
            return Ok(if pages.is_empty() {
                around(&classes)
            } else {
                BrowserPart::Page(pages)
            });
        };
        if is_document(&place)? {
            pages.push(address(&place));
        } else if pages.is_empty() {
            classes.push(class_of(&place)?);
        }
        // SAFETY: objets COM vivants, lus sur le fil qui les a créés.
        current = found(unsafe { walker.GetParentElement(&place) })?;
    }
    // Trop profond pour être lu en entier : sans la page qui l'entoure, l'élément ne se juge pas.
    Err(ControlError::Interrupted)
}

/// Partie d'un élément qui n'est dans aucune page, d'après sa classe et celles qui l'entourent. Un bouton peut
/// contenir une image, qui reçoit alors la souris. Un élément retiré d'une page pendant la lecture n'est plus
/// dans la fenêtre : sa classe ne vaut rien.
fn around(classes: &[String]) -> BrowserPart {
    let is_near = |names: &[&str]| {
        classes
            .iter()
            .take(2)
            .any(|class| names.contains(&class.as_str()))
    };
    if !classes.iter().any(|class| class == WINDOW) {
        BrowserPart::Other
    } else if classes.first().is_some_and(|class| class == ADDRESS_BAR) {
        BrowserPart::AddressBar
    } else if is_near(&NAVIGATION) {
        BrowserPart::Navigation
    } else {
        BrowserPart::Other
    }
}

pub(super) fn children(
    walker: &IUIAutomationTreeWalker,
    element: &IUIAutomationElement,
) -> Result<Vec<IUIAutomationElement>, ControlError> {
    let mut children = Vec::new();
    // SAFETY: comme `part`.
    let mut next = found(unsafe { walker.GetFirstChildElement(element) })?;
    while let Some(child) = next {
        if children.len() == MAX_ELEMENTS {
            return Err(ControlError::Interrupted);
        }
        // SAFETY: comme `part`.
        next = found(unsafe { walker.GetNextSiblingElement(&child) })?;
        children.push(child);
    }
    Ok(children)
}

/// Élément rendu par Windows, s'il existe : son absence est une erreur sans code. Toute autre erreur compte, car
/// une page oubliée partirait dans l'image sans accord.
fn found(
    element: windows::core::Result<IUIAutomationElement>,
) -> Result<Option<IUIAutomationElement>, ControlError> {
    match element {
        Ok(element) => Ok(Some(element)),
        Err(error) if error.code().is_ok() => Ok(None),
        Err(error) => Err(error.into()),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn around_of(classes: &[&str]) -> BrowserPart {
        let classes: Vec<String> = classes.iter().map(|&class| class.to_owned()).collect();
        around(&classes)
    }

    #[test]
    fn should_trust_class_only_when_inside_the_browser_window() {
        // Act
        let parts = [
            around_of(&["OmniboxViewViews", "LocationBarView", "BrowserRootView"]),
            around_of(&["", "ReloadButton", "ToolbarView", "BrowserRootView"]),
            around_of(&["ReloadButton"]),
            around_of(&["TabCloseButton", "BrowserRootView"]),
        ];

        // Assert
        assert!(
            parts
                == [
                    BrowserPart::AddressBar,
                    BrowserPart::Navigation,
                    BrowserPart::Other,
                    BrowserPart::Other,
                ]
        );
    }
}
