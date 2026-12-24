/**
 * Contrat IPC avec le cœur Rust (ADR-0014), en miroir de `crates/nexus-session/src/ipc/`.
 * Les champs sont en camelCase ; une erreur ne porte qu'un code, traduit par `src/i18n/fr.ts`.
 */

export type Autonomy = "cautious" | "free";

export type Capability =
  "memory" | "organization" | "files" | "applications" | "web" | "screen" | "input";

export type RiskLevel = "read" | "reversible" | "sensitive" | "critical";

export interface ProfileSummary {
  readonly id: string;
  readonly displayName: string;
  readonly hasPin: boolean;
}

/** Auteur d'un message de l'historique. */
export type HistoryRole = "user" | "assistant";

/** Message de la conversation ouverte, relu au déverrouillage. */
export interface HistoryEntry {
  /** Rang dans la conversation, unique. */
  readonly seq: number;
  readonly role: HistoryRole;
  /** Instant RFC 3339, en UTC. */
  readonly at: string;
  readonly text: string;
  /** Le texte a été coupé par le cœur. */
  readonly truncated: boolean;
}

/** Application d'une liste à cocher : bloquée, ou pilotable au clavier et à la souris. */
export interface Application {
  readonly id: string;
  readonly name: string;
  /** Cochée dans cette liste. */
  readonly selected: boolean;
  /** Faux si l'application cochée n'est plus installée ou n'est plus proposée. */
  readonly available: boolean;
  /** Fichier du programme ouvert ; `null` pour une application du Store. */
  readonly program: string | null;
  /** Le raccourci passe ses propres arguments au programme. */
  readonly hasArguments: boolean;
}

/** Dossier que le profil ouvre à NEXUS. */
export interface AllowedFolder {
  readonly id: number;
  readonly path: string;
  /** Faux si le dossier a disparu, a été remplacé ou n'est pas lisible. */
  readonly available: boolean;
}

/** Rappel manqué, pas encore vu. */
export interface MissedReminder {
  readonly id: number;
  readonly text: string;
  /** Instant prévu, RFC 3339, en UTC. */
  readonly dueAt: string;
}

export interface MissedReminders {
  /** Nombre total, qui peut dépasser celui des rappels reçus. */
  readonly total: number;
  /** Du plus récent au plus ancien. */
  readonly reminders: readonly MissedReminder[];
}

/** Souvenir du profil, avec sa provenance (ADR-0027). */
export interface Memory {
  readonly id: number;
  readonly content: string;
  /** Instant RFC 3339, en UTC. */
  readonly updatedAt: string;
  /** `null` pour un souvenir d'avant l'enregistrement des provenances. */
  readonly writer: "conversation" | "routine" | "user" | null;
  /** Contenus extérieurs reçus avant l'écriture : le texte a pu en venir. */
  readonly outside: readonly ("file" | "web" | "screen")[];
  /** Numéro partagé par les souvenirs qui se ressemblent. */
  readonly group: number | null;
}

/** Routine saisie dans les réglages. */
export interface RoutineInput {
  readonly text: string;
  /** Un bit par jour, lundi au bit 0. */
  readonly days: number;
  /** Minute du jour, à Paris. */
  readonly minute: number;
  /** Dépense maximale d'une exécution, en micro-dollars. */
  readonly capMicros: number;
}

/** Demande faite à heure fixe (ADR-0025). */
export interface Routine extends RoutineInput {
  readonly id: number;
  readonly active: boolean;
  /** Échéance passée : `due` si c'est l'heure, `missed` si le profil n'était pas ouvert. */
  readonly pending: "due" | "missed" | null;
}

/** Prochain rappel en attente. */
export interface NextReminder {
  readonly text: string;
  /** Instant prévu, RFC 3339, en UTC. */
  readonly dueAt: string;
}

/** Repères du jour du profil ouvert. */
export interface DaySummary {
  readonly nextReminder: NextReminder | null;
  readonly openTasks: number;
  /** Échéance la plus proche parmi les tâches à faire (AAAA-MM-JJ). */
  readonly nextTaskDue: string | null;
}

export interface PinReset {
  readonly resetBy: string;
  /** Instant RFC 3339, en UTC. */
  readonly at: string;
}

export interface ActiveProfile extends ProfileSummary {
  /** De la plus récente à la plus ancienne. */
  readonly pinResets: readonly PinReset[];
}

export interface ProfileSettings {
  readonly displayName: string;
  readonly autonomy: Autonomy;
  readonly capabilities: readonly Capability[];
  readonly monthlyBudgetMicros: number | null;
  readonly hasPin: boolean;
  /** De la plus récente à la plus ancienne. */
  readonly pinResets: readonly PinReset[];
}

export interface ProfileSettingsInput {
  readonly displayName: string;
  readonly autonomy: Autonomy;
  readonly capabilities: readonly Capability[];
  readonly monthlyBudgetMicros: number | null;
}

export interface EmergencyShortcutStatus {
  readonly registered: boolean;
  /** Raccourci au format de Tauri, par exemple `control+alt+Escape`. */
  readonly shortcut: string;
}

/** Dépense du mois face au budget ; `under` quand aucun budget n'est réglé. */
export type BudgetStatus = "under" | "alert" | "exhausted";

/** Dépense du profil actif pour le mois de facturation en cours, à l'heure de Paris. */
export interface MonthlyUsage {
  readonly year: number;
  /** De 1 à 12. */
  readonly month: number;
  readonly spentMicros: number;
  readonly budgetMicros: number | null;
  readonly status: BudgetStatus;
}

export interface ApiKeyStatus {
  readonly configured: boolean;
}

export interface AutostartStatus {
  /** Faux quand NEXUS n'est pas installé : le réglage n'a alors pas d'effet. */
  readonly available: boolean;
  readonly enabled: boolean;
}

/** Dernières sauvegardes ; les jours sont au format `2026-12-24`. */
export interface BackupStatus {
  readonly lastLocal: string | null;
  /** Noms des profils absents de cette copie, base abîmée ou disparue. */
  readonly notSaved: readonly string[];
  /** Dossier choisi pour la seconde copie. */
  readonly folder: string | null;
  /** Faux si le disque est débranché ou si le dossier des sauvegardes n'y est plus. */
  readonly folderAvailable: boolean;
  readonly lastInFolder: string | null;
}

/** Copie d'un profil : sur ce PC ou dans le dossier choisi, au jour `2026-12-24`. */
export interface BackupCopy {
  readonly place: "computer" | "folder";
  /** Autre installation de NEXUS dont vient la copie ; `null` pour celle-ci. */
  readonly installation: string | null;
  readonly day: string;
}

export interface VoiceStatus {
  /** Le profil a activé la voix. */
  readonly enabled: boolean;
  /** Les fichiers de la voix sont sur le PC. */
  readonly installed: boolean;
  /** Le raccourci clavier répond ; faux aussi quand la voix n'est pas prête. */
  readonly shortcut: boolean;
  readonly speech: SpeechStatus;
  readonly wake: WakeStatus;
  readonly totalBytes: number;
  /** Ce qu'il reste à télécharger. */
  readonly missingBytes: number;
  /** Octets déjà reçus ; `null` hors d'un téléchargement. */
  readonly receivedBytes: number | null;
  /** Raison de l'échec du dernier téléchargement. */
  readonly failure: IpcErrorCode | null;
}

/** Lecture des réponses à voix haute. */
export interface SpeechStatus {
  /** NEXUS lit ses réponses aux messages dictés. */
  readonly enabled: boolean;
  /** Voix choisie, à partir de zéro. */
  readonly voice: number;
  /** Les fichiers de la parole sont sur le PC. */
  readonly installed: boolean;
}

/** Appel « Nexus » à la voix. */
export interface WakeStatus {
  readonly enabled: boolean;
  /** Son détecteur de parole est sur le PC. */
  readonly installed: boolean;
}

/**
 * Micro de l'appel « Nexus » : fermé, ouvert en attente du nom, ouvert en attente de la demande, ou
 * fermé jusqu'à ce que l'utilisateur le rouvre.
 */
export type WakeState = "off" | "listening" | "attentive" | "paused";

/** Pourquoi une écoute finit sans texte. */
export type VoiceStopReason = "tooShort" | "nothingHeard" | "cancelled";

/** Étape d'une écoute ou d'une lecture ; le son lui-même n'arrive jamais dans l'interface. */
export type VoiceEvent =
  | { readonly kind: "opening" }
  | { readonly kind: "listening" }
  | { readonly kind: "writing" }
  /** `cutShort` : coupé par la durée maximale, le texte attend que l'utilisateur l'envoie. */
  | { readonly kind: "heard"; readonly text: string; readonly cutShort: boolean }
  | { readonly kind: "stopped"; readonly reason: VoiceStopReason }
  | { readonly kind: "failed"; readonly code: IpcErrorCode }
  /** NEXUS commence ou finit de lire ; une écoute peut suivre son cours. */
  | { readonly kind: "speaking"; readonly active: boolean }
  | { readonly kind: "waking"; readonly state: WakeState }
  | { readonly kind: "speechFailed"; readonly code: IpcErrorCode };

export type TurnOutcome =
  | "completed"
  | "truncated"
  | "refused"
  | "cancelled"
  | "toolLimitReached"
  | "taskCapReached"
  | "routineCapReached"
  | "routineRefused";

export type StepStatus = "todo" | "doing" | "done" | "dropped";

/** Étape du plan d'une demande (ADR-0026). */
export interface PlanStep {
  readonly text: string;
  readonly status: StepStatus;
}

export type ConfirmationClosedReason = "answered" | "expired" | "cancelled";

export type RestartReason = "compactionFailed" | "historyUnreadable";

/** Clé i18n de l'action à confirmer. */
export type ConfirmationAction =
  | "tools.memory.remember"
  | "tools.memory.forget"
  | "tools.memory.search"
  | "tools.memory.update"
  | "tools.notes.create"
  | "tools.notes.search"
  | "tools.notes.update"
  | "tools.notes.delete"
  | "tools.tasks.add"
  | "tools.tasks.list"
  | "tools.tasks.complete"
  | "tools.tasks.reopen"
  | "tools.tasks.update"
  | "tools.tasks.delete"
  | "tools.reminders.set"
  | "tools.reminders.list"
  | "tools.reminders.cancel"
  | "tools.apps.search"
  | "tools.apps.open"
  | "tools.files.list"
  | "tools.files.search"
  | "tools.files.read"
  | "tools.files.createFolder"
  | "tools.files.createFile"
  | "tools.files.move"
  | "tools.files.moveFolder"
  | "tools.files.append"
  | "tools.files.edit"
  | "tools.files.trashFile"
  | "tools.files.trashFolder"
  | "tools.web.search"
  | "tools.web.readPage"
  | "tools.screen.look"
  | "tools.control.use"
  | "tools.control.click"
  | "tools.control.scroll"
  | "tools.control.press"
  | "tools.control.write"
  | "tools.control.extend"
  | "tools.control.visit";

/** Geste fait dans une application. */
export type WindowGesture = "click" | "scroll" | "press" | "write";

export type TurnEvent =
  /** Le message de l'utilisateur est enregistré : un échec qui suit ne le perd plus. */
  | { readonly kind: "messageStored" }
  | { readonly kind: "textDelta"; readonly text: string }
  | { readonly kind: "budgetAlert" }
  | { readonly kind: "toolCall"; readonly tool: string }
  | {
      readonly kind: "confirmationRequested";
      readonly id: number;
      readonly tool: string;
      readonly capability: Capability;
      readonly risk: RiskLevel;
      readonly action: ConfirmationAction;
      readonly detail: string;
      /** Où l'action a lieu, affiché à part du détail. */
      readonly place?: string;
      /** Texte remplacé, affiché à part du nouveau. */
      readonly replaced?: string;
      readonly expiresInSeconds: number;
    }
  | {
      readonly kind: "confirmationClosed";
      readonly id: number;
      readonly reason: ConfirmationClosedReason;
    }
  | {
      readonly kind: "acting";
      readonly application: string;
      readonly gesture: WindowGesture;
    }
  | { readonly kind: "plan"; readonly steps: readonly PlanStep[] }
  | { readonly kind: "compacting" }
  | { readonly kind: "conversationRestarted"; readonly reason: RestartReason };

export type IpcErrorCode =
  | "NO_ACTIVE_PROFILE"
  | "TURN_IN_PROGRESS"
  | "EMPTY_MESSAGE"
  | "MESSAGE_TOO_LONG"
  | "PIN_REJECTED"
  | "PIN_LOCKED"
  | "INVALID_PIN_FORMAT"
  | "CANNOT_RESET_OWN_PIN"
  | "NO_PIN_TO_RESET"
  | "INVALID_PROFILE_ID"
  | "INVALID_DISPLAY_NAME"
  | "UNKNOWN_CAPABILITY"
  | "UNAVAILABLE_CAPABILITY"
  | "UNKNOWN_AUTONOMY"
  | "INVALID_BUDGET"
  | "PROFILE_NOT_FOUND"
  | "PROFILE_ALREADY_EXISTS"
  | "DISPLAY_NAME_TAKEN"
  | "DATA_TOO_NEW"
  | "API_KEY_MISSING"
  | "INVALID_API_KEY_FORMAT"
  | "PROFILE_OPEN"
  | "CONFIRMATION_UNKNOWN"
  | "BUDGET_EXHAUSTED"
  | "INVALID_API_KEY"
  | "CREDIT_EXHAUSTED"
  | "RATE_LIMITED"
  | "OVERLOADED"
  | "NETWORK"
  | "TIMEOUT"
  | "API_ERROR"
  | "KEYRING_UNAVAILABLE"
  | "AUTOSTART_UNAVAILABLE"
  | "UNKNOWN_APPLICATION"
  | "INVALID_SITE"
  | "INVALID_MEMORY"
  | "MEMORY_NOT_FOUND"
  | "MEMORY_CHANGED"
  | "INVALID_ROUTINE"
  | "TOO_MANY_ROUTINES"
  | "ROUTINE_NOT_DUE"
  | "ROUTINE_NOT_FOUND"
  | "APPLICATIONS_UNAVAILABLE"
  | "FOLDER_REFUSED"
  | "BACKUP_FOLDER_REFUSED"
  | "BACKUP_MISSING"
  | "BACKUP_DAMAGED"
  | "PROFILE_DATA_MISSING"
  | "FOLDER_ALREADY_ALLOWED"
  | "FOLDER_CHOICE_EXPIRED"
  | "TOO_MANY_FOLDERS"
  | "FOLDER_UNAVAILABLE"
  | "UNKNOWN_LINK"
  | "LINK_UNAVAILABLE"
  | "VOICE_DISABLED"
  | "VOICE_NOT_INSTALLED"
  | "MICROPHONE_UNAVAILABLE"
  | "MICROPHONE_DENIED"
  | "SPEECH_UNAVAILABLE"
  | "LOUDSPEAKER_UNAVAILABLE"
  | "READING_FAILED"
  | "VOICE_DOWNLOAD_FAILED"
  | "VOICE_DISK_FAILED"
  | "STORAGE"
  | "INTERNAL";

export interface IpcError {
  readonly code: IpcErrorCode;
  /** Secondes avant un nouvel essai, pour `PIN_LOCKED`. */
  readonly retryAfterSeconds?: number;
  /** Code HTTP de l'API, pour `API_ERROR`. */
  readonly status?: number;
}
