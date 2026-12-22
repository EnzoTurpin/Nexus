//! Refus et échecs des fichiers, tels que Claude peut les expliquer à l'utilisateur.

use crate::error::AgentError;
use crate::files::FileError;
use crate::tools::ToolError;

/// Réponse à Claude quand un fichier ne se lit pas ou ne se change pas.
pub(super) fn file_error(error: FileError) -> ToolError {
    match error {
        FileError::NotFound => ToolError::NotFound,
        FileError::NotText => ToolError::Refused(
            "NEXUS ne lit que les fichiers texte (txt, md, csv, code…) : ce fichier n'en est pas \
             un. Les PDF et les documents Word ne sont pas encore pris en charge.",
        ),
        FileError::TooLarge => ToolError::Refused("Ce fichier dépasse 5 Mo : NEXUS ne le lit pas."),
        FileError::Secret => ToolError::Refused(
            "D'après son nom, ce fichier peut contenir des mots de passe ou des clés : NEXUS n'y \
             touche jamais. Dis-le à l'utilisateur, sans chercher une autre façon de faire.",
        ),
        FileError::Changed => ToolError::Changed,
        FileError::Cancelled => ToolError::Cancelled,
        FileError::Unavailable => ToolError::Failed(AgentError::Files),
        refused => ToolError::Refused(refusal(refused)),
    }
}

/// Raison d'un changement impossible, telle que Claude peut l'expliquer.
const fn refusal(error: FileError) -> &'static str {
    match error {
        FileError::Linked => {
            "Ce fichier a plusieurs noms sur le disque (lien physique) : NEXUS n'y touche pas."
        }
        FileError::Exists => {
            "Un élément porte déjà ce nom à cet endroit : rien n'a été écrasé. Donne le chemin \
             complet, nom compris, ou choisis un autre nom."
        }
        FileError::BadName => {
            "Windows n'accepte pas ce nom, ou NEXUS le refuse. Choisis-en un autre."
        }
        FileError::NotWritable => {
            "NEXUS ne crée et ne modifie que des fichiers texte (txt, md, csv, json…), jamais un \
             programme, un script, une page web ou un fichier qu'un outil de développement exécute, \
             et ne change pas l'extension d'un fichier."
        }
        FileError::Destination => {
            "Impossible : un dossier autorisé ne se déplace pas et ne se jette pas, et un dossier ne \
             va pas dans son propre contenu."
        }
        FileError::OtherDisk => "NEXUS ne déplace rien d'un disque à l'autre.",
        FileError::NotUnique => {
            "old_text est absent du fichier, ou présent plusieurs fois. Relis le fichier et donne un \
             passage exact, plus long s'il se répète. Un caractère invisible du fichier, que la lecture \
             ne montre pas, peut aussi l'empêcher."
        }
        FileError::Encoding => {
            "Ce texte ne peut pas s'écrire dans l'encodage du fichier, ou le fichier est abîmé : rien \
             n'a été modifié."
        }
        FileError::HoldsSecret => {
            "Ce dossier contient un fichier de mots de passe ou de clés, ou des données \
             d'applications : NEXUS n'y touche pas. L'utilisateur peut le faire lui-même."
        }
        FileError::Unverified => {
            "Ce dossier est trop grand ou en partie illisible : NEXUS n'a pas pu vérifier tout son \
             contenu, et n'a rien fait."
        }
        other => disk_refusal(other),
    }
}

/// Raison d'un échec qui vient du disque ou de Windows.
const fn disk_refusal(error: FileError) -> &'static str {
    match error {
        FileError::NoRecycleBin => {
            "Windows ne peut pas mettre cet élément à la corbeille et le supprimerait pour de bon : \
             NEXUS n'a rien fait."
        }
        FileError::Deleted => {
            "ATTENTION : Windows a supprimé cet élément pour de bon au lieu de le mettre à la \
             corbeille. Dis-le tout de suite à l'utilisateur."
        }
        FileError::PathTooLong => {
            "Le chemin est trop long pour la corbeille de Windows : NEXUS n'a rien fait."
        }
        FileError::Damaged => {
            "ATTENTION : l'écriture a échoué en cours de route et l'ancien contenu n'a pas pu être \
             remis. Dis à l'utilisateur de vérifier ce fichier."
        }
        FileError::Busy => "Un autre programme utilise ce fichier. L'utilisateur doit le fermer.",
        _ => {
            "Windows refuse : l'élément, ou un fichier qu'il contient, est peut-être ouvert dans un \
             autre programme, en lecture seule ou protégé."
        }
    }
}
