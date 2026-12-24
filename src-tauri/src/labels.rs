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
/// `voice.wake.answer`, dit à voix haute quand « Nexus » est appelé seul
pub const VOICE_CALLED: &str = "Oui ?";
/// `tray.icon.listening`, micro ouvert en attente de « Nexus »
pub const TRAY_TOOLTIP_LISTENING: &str = "NEXUS : micro ouvert, dis « Nexus »";
/// `tray.menu.pauseWaking`
pub const TRAY_PAUSE_WAKING: &str = "Couper le micro (appel « Nexus »)";
/// `tray.menu.resumeWaking`
pub const TRAY_RESUME_WAKING: &str = "Rouvrir le micro (appel « Nexus »)";
/// `control.notification.title`
pub const CONTROL_TITLE: &str = "NEXUS — Tâche en pause";
/// `control.notification.sensitive`
pub const CONTROL_SENSITIVE: &str = "Une action demande ton accord";
/// `control.notification.limit`
pub const CONTROL_LIMIT: &str = "La limite de la tâche est atteinte : continuer ?";
/// `control.notification.hint`
pub const CONTROL_HINT: &str = "Réponds dans NEXUS sous 2 minutes, sinon la tâche s'arrête";
/// `routines.notification.title`
pub const ROUTINE_TITLE: &str = "NEXUS — Routine";
/// `routines.notification.done`
pub const ROUTINE_DONE: &str = "Ta routine est prête";
/// `routines.notification.stopped`
pub const ROUTINE_STOPPED: &str = "Ta routine s'est arrêtée avant la fin";
/// `routines.notification.hint`
pub const ROUTINE_HINT: &str = "Ouvre NEXUS pour en savoir plus";
/// `profileSettings.folders.pickerTitle`
pub const PICK_FOLDER_TITLE: &str = "Dossier à autoriser pour NEXUS";
