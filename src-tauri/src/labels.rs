//! Textes affichés par le cœur Rust. Le français est la langue de référence ; la clé i18n
//! équivalente (`<module>.<composant>.<element>`) figure au-dessus de chaque texte.

/// `tray.menu.open`
pub const TRAY_OPEN: &str = "Ouvrir NEXUS";
/// `tray.menu.emergencyStop`, quand le raccourci est enregistré
pub const TRAY_EMERGENCY_STOP_SHORTCUT: &str = "Arrêt d'urgence (Ctrl+Alt+Échap)";
/// `tray.menu.emergencyStopNoShortcut`, quand une autre application a pris le raccourci
pub const TRAY_EMERGENCY_STOP: &str = "Arrêt d'urgence";
/// `tray.menu.quit`
pub const TRAY_QUIT: &str = "Quitter";
/// `tray.icon.tooltip`
pub const TRAY_TOOLTIP: &str = "NEXUS";
/// `reminders.notification.title`
pub const REMINDER_TITLE: &str = "NEXUS — Rappel";
/// `reminders.notification.lockedProfile`, suivi du nom du profil verrouillé
pub const REMINDER_FOR: &str = "Rappel pour";
/// `reminders.notification.scheduledFor`, suivi de la date et de l'heure prévues
pub const REMINDER_SCHEDULED_FOR: &str = "Programmé pour le";
/// `reminders.notification.dateFormat`, format `strftime` de la date prévue
pub const REMINDER_DATE_FORMAT: &str = "%d/%m à %H:%M";
/// `reminders.notification.missedOne`, suivi du nom du profil
pub const MISSED_ONE_FOR: &str = "1 rappel manqué pour";
/// `reminders.notification.missedMany`, précédé du nombre et suivi du nom du profil
pub const MISSED_MANY_FOR: &str = "rappels manqués pour";
/// `reminders.notification.missedHint`
pub const MISSED_HINT: &str = "Ouvre NEXUS pour les voir";
/// `voice.settings.sample`, dit à voix haute pour choisir une voix
pub const VOICE_SAMPLE: &str = "Bonjour, je suis NEXUS. Il est 10 h 30, et je suis prêt à t'aider.";
/// `profileSettings.folders.pickerTitle`
pub const PICK_FOLDER_TITLE: &str = "Dossier à autoriser pour NEXUS";
