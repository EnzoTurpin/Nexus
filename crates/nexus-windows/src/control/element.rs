//! Ce que Windows dit d'un bouton ou d'un champ (UI Automation).

use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Ole::{
    SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationTreeWalker,
    IUIAutomationValuePattern, UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID,
    UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId, UIA_DataItemControlTypeId,
    UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_HeaderItemControlTypeId,
    UIA_HyperlinkControlTypeId, UIA_ListItemControlTypeId, UIA_MenuItemControlTypeId,
    UIA_RadioButtonControlTypeId, UIA_ScrollBarControlTypeId, UIA_SliderControlTypeId,
    UIA_SpinnerControlTypeId, UIA_SplitButtonControlTypeId, UIA_TabItemControlTypeId,
    UIA_ThumbControlTypeId, UIA_TreeItemControlTypeId, UIA_ValuePatternId,
};
use windows::core::Interface as _;

use super::browser::{BrowserPart, part};
use super::{ControlError, ScreenPoint};
use crate::com::on_com_thread;

/// Une application figée ne bloque pas la tâche au-delà, en millisecondes.
const TIMEOUT_MILLIS: u32 = 2_000;

/// Parents consultés pour trouver le bouton d'une image ou d'un texte.
const MAX_PARENTS: usize = 5;

/// Au-delà, un champ d'une ligne ne se montre plus en entier à l'utilisateur.
const MAX_VALUE_CHARS: usize = 1_000;

/// Éléments qui se cliquent.
const CONTROLS: [UIA_CONTROLTYPE_ID; 17] = [
    UIA_ButtonControlTypeId,
    UIA_CheckBoxControlTypeId,
    UIA_ComboBoxControlTypeId,
    UIA_DataItemControlTypeId,
    UIA_EditControlTypeId,
    UIA_HeaderItemControlTypeId,
    UIA_HyperlinkControlTypeId,
    UIA_ListItemControlTypeId,
    UIA_MenuItemControlTypeId,
    UIA_RadioButtonControlTypeId,
    UIA_ScrollBarControlTypeId,
    UIA_SliderControlTypeId,
    UIA_SpinnerControlTypeId,
    UIA_SplitButtonControlTypeId,
    UIA_TabItemControlTypeId,
    UIA_ThumbControlTypeId,
    UIA_TreeItemControlTypeId,
];

/// Bouton, champ ou texte sous la souris ou le clavier. Ce qu'il dit est personnel : pas de `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct Element {
    /// Son nom, puis celui du bouton qui le contient.
    pub names: Vec<String>,
    pub kind: ElementKind,
    pub is_password: bool,
    /// La molette et les flèches en changent la valeur : liste déroulante, curseur ou nombre.
    pub is_adjustable: bool,
    /// Contenu d'un champ d'une ligne, ou adresse d'un lien, sauf mot de passe ou contenu trop long.
    pub value: Option<String>,
    /// Partie du navigateur, quand la fenêtre en est un.
    pub part: Option<BrowserPart>,
    /// Numéro donné par Windows, le même tant que l'élément existe.
    id: Vec<i32>,
}

impl Element {
    /// Vrai si `other` est le même champ, dont le nom ou le contenu a pu changer pendant la saisie.
    pub(super) fn is_same_field(&self, other: &Self) -> bool {
        !self.id.is_empty() && self.id == other.id && self.kind == other.kind
    }

    /// Vrai si `other` est le même élément, et dit toujours la même chose.
    pub(super) fn is_unchanged(&self, other: &Self) -> bool {
        self.is_same_field(other)
            && self.names == other.names
            && self.is_password == other.is_password
            // Une page peut changer la cible d'un lien au survol.
            && (self.kind != ElementKind::Link || self.value == other.value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementKind {
    /// Champ où l'on peut écrire. `multiline` seulement si Windows le dit : Entrée y va à la ligne.
    Text {
        multiline: bool,
    },
    /// Bouton ou case.
    Control,
    Link,
    /// Élément d'une liste, d'un arbre ou d'un tableau : un double-clic peut ouvrir un fichier.
    Item,
    /// Rien de précis : l'application ne décrit pas ce qu'il y a là.
    Unknown,
}

/// Élément affiché à `point`. Sa partie du navigateur n'est lue que si `in_browser`.
pub(super) fn element_at(point: ScreenPoint, in_browser: bool) -> Result<Element, ControlError> {
    read(in_browser, move |automation| {
        // SAFETY: le point est passé par valeur ; l'objet vient d'être créé sur ce fil.
        unsafe {
            automation.ElementFromPoint(POINT {
                x: point.x,
                y: point.y,
            })
        }
    })
}

/// Élément qui reçoit le clavier, lu comme [`element_at`].
pub(super) fn focused_element(in_browser: bool) -> Result<Element, ControlError> {
    // SAFETY: aucun argument ; l'objet vient d'être créé sur ce fil.
    read(in_browser, |automation| unsafe {
        automation.GetFocusedElement()
    })
}

fn read(
    in_browser: bool,
    find: impl FnOnce(&IUIAutomation) -> windows::core::Result<IUIAutomationElement> + Send + 'static,
) -> Result<Element, ControlError> {
    with_automation(move |automation, walker| {
        let found = find(automation)?;
        let mut described = describe(&found, walker)?;
        if in_browser {
            described.part = Some(part(&found, walker)?);
        }
        Ok(described)
    })
}

/// Fait `work` avec UI Automation, sur un fil à part.
pub(super) fn with_automation<T: Send + 'static>(
    work: impl FnOnce(&IUIAutomation, &IUIAutomationTreeWalker) -> Result<T, ControlError>
    + Send
    + 'static,
) -> Result<T, ControlError> {
    on_com_thread(move || {
        // SAFETY: COM est ouvert sur ce fil pour toute la fermeture ; les appels suivants ne prennent que
        // des valeurs.
        let (automation, walker) = unsafe {
            let automation: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            automation.SetConnectionTimeout(TIMEOUT_MILLIS)?;
            automation.SetTransactionTimeout(TIMEOUT_MILLIS)?;
            let walker = automation.ControlViewWalker()?;
            (automation.cast::<IUIAutomation>()?, walker)
        };
        work(&automation, &walker)
    })
}

fn describe(
    element: &IUIAutomationElement,
    walker: &IUIAutomationTreeWalker,
) -> Result<Element, ControlError> {
    // SAFETY: objets COM vivants, lus sur le fil qui les a créés ; aucun pointeur n'est passé.
    let (control, name, is_password) = unsafe {
        (
            element.CurrentControlType()?,
            element.CurrentName()?.to_string(),
            element.CurrentIsPassword()?.as_bool(),
        )
    };
    let mut described = Element {
        names: vec![name],
        kind: kind(element, control),
        is_password,
        is_adjustable: is_adjustable(control),
        value: None,
        part: None,
        id: runtime_id(element)?,
    };
    if described.kind == (ElementKind::Text { multiline: false }) {
        // SAFETY: objets COM vivants, lus sur le fil qui les a créés. Sans parent, Windows rend une erreur.
        let parent = unsafe {
            walker
                .GetParentElement(element)
                .and_then(|parent| parent.CurrentControlType())
        };
        described.is_adjustable |= parent.is_ok_and(is_adjustable);
        described.value = (!is_password).then(|| value(element)).flatten();
    }
    if described.kind == ElementKind::Link {
        described.value = value(element);
    }
    if CONTROLS.contains(&control) || matches!(described.kind, ElementKind::Text { .. }) {
        return Ok(described);
    }
    name_by_control(&mut described, element, walker)?;
    Ok(described)
}

/// Complète `described`, une image ou un texte, par le bouton ou le lien qui le contient.
fn name_by_control(
    described: &mut Element,
    element: &IUIAutomationElement,
    walker: &IUIAutomationTreeWalker,
) -> Result<(), ControlError> {
    let mut child = element.clone();
    for _ in 0..MAX_PARENTS {
        // SAFETY: objets COM vivants, lus sur le fil qui les a créés. Sans parent, Windows rend une erreur sans code : la recherche s'arrête.
        let Ok(parent) = (unsafe { walker.GetParentElement(&child) }) else {
            break;
        };
        // SAFETY: comme plus haut.
        let (control, name) = unsafe {
            (
                parent.CurrentControlType()?,
                parent.CurrentName()?.to_string(),
            )
        };
        if CONTROLS.contains(&control) {
            described.names.push(name);
            described.kind = clickable(control);
            if described.kind == ElementKind::Link {
                described.value = value(&parent);
            }
            described.is_adjustable = is_adjustable(control);
            break;
        }
        child = parent;
    }
    Ok(())
}

fn kind(element: &IUIAutomationElement, control: UIA_CONTROLTYPE_ID) -> ElementKind {
    let is_document = control == UIA_DocumentControlTypeId;
    let may_hold_text =
        is_document || control == UIA_EditControlTypeId || control == UIA_ComboBoxControlTypeId;
    if may_hold_text && is_editable(element) {
        ElementKind::Text {
            multiline: is_document,
        }
    } else if CONTROLS.contains(&control) {
        clickable(control)
    } else {
        // Un texte affiché aussi : s'il réagit au clic, l'application ne le dit pas.
        ElementKind::Unknown
    }
}

/// Contrôles dont la molette et les flèches changent la valeur.
fn is_adjustable(control: UIA_CONTROLTYPE_ID) -> bool {
    [
        UIA_ComboBoxControlTypeId,
        UIA_SliderControlTypeId,
        UIA_SpinnerControlTypeId,
    ]
    .contains(&control)
}

fn clickable(control: UIA_CONTROLTYPE_ID) -> ElementKind {
    let items = [
        UIA_DataItemControlTypeId,
        UIA_ListItemControlTypeId,
        UIA_TreeItemControlTypeId,
    ];
    if items.contains(&control) {
        ElementKind::Item
    } else if control == UIA_HyperlinkControlTypeId {
        ElementKind::Link
    } else {
        ElementKind::Control
    }
}

fn runtime_id(element: &IUIAutomationElement) -> windows::core::Result<Vec<i32>> {
    // SAFETY: objet COM vivant ; le tableau rendu nous appartient, contient des entiers de 32 bits sur une
    // dimension, et n'est lu qu'entre ses bornes avant d'être libéré.
    unsafe {
        let array = element.GetRuntimeId()?;
        let read = (|| {
            (SafeArrayGetLBound(array, 1)?..=SafeArrayGetUBound(array, 1)?)
                .map(|index| {
                    let mut value = 0_i32;
                    SafeArrayGetElement(array, &raw const index, (&raw mut value).cast())?;
                    Ok(value)
                })
                .collect()
        })();
        SafeArrayDestroy(array)?;
        read
    }
}

/// Contenu de `element`, s'il se lit et reste d'une longueur raisonnable.
fn value(element: &IUIAutomationElement) -> Option<String> {
    // SAFETY: comme `is_editable`.
    let read = unsafe {
        element
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .and_then(|value| value.CurrentValue())
    };
    match read {
        Ok(value) => {
            Some(value.to_string()).filter(|value| value.chars().count() <= MAX_VALUE_CHARS)
        }
        Err(error) => {
            tracing::debug!(code = %error.code(), "contenu du champ illisible");
            None
        }
    }
}

/// Vrai si l'application dit qu'on peut écrire dans `element` ; faux si elle ne dit rien.
fn is_editable(element: &IUIAutomationElement) -> bool {
    // SAFETY: objet COM vivant, lu sur le fil qui l'a créé ; aucun pointeur n'est passé.
    unsafe {
        element
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .and_then(|value| value.CurrentIsReadOnly())
            .is_ok_and(|read_only| !read_only.as_bool())
    }
}
