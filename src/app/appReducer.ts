import type {
  ActiveProfile,
  ApiKeyStatus,
  EmergencyShortcutStatus,
  IpcErrorCode,
  ProfileSummary,
} from "../types/Ipc.types";

export type MainView = "chat" | "settings";

/** Écran affiché ; `main` n'existe qu'avec un profil déverrouillé. */
export type Screen =
  | { readonly name: "boot" }
  | { readonly name: "bootFailed"; readonly error: unknown }
  | { readonly name: "apiKeySetup" }
  | { readonly name: "profiles" }
  /** Paramètres généraux, ouverts depuis le choix du profil sans profil ni PIN (ADR-0014). */
  | { readonly name: "generalSettings" }
  | {
      readonly name: "main";
      readonly view: MainView;
      /** Réglages quittés malgré l'utilisateur : ils restent montés, avec ce qu'il y changeait. */
      readonly settingsSetAside?: boolean;
    };

export interface AppState {
  readonly screen: Screen;
  readonly profiles: readonly ProfileSummary[];
  readonly activeProfile: ActiveProfile | null;
  readonly apiKeyConfigured: boolean;
  /**
   * Faux quand une autre application a pris Ctrl+Alt+Échap ; `null` quand son état n'a pas pu
   * être relu, ce que l'interface dit aussi.
   */
  readonly shortcutRegistered: boolean | null;
  /** Échec de la dernière lecture à voix haute, montré dans la conversation et les réglages. */
  readonly speechFailure: IpcErrorCode | null;
  /** Micro ouvert : les boîtes modales le redisent, elles cachent le témoin de la conversation. */
  readonly microphoneOpen: boolean;
}

/** Ce que le cœur Rust dit de lui au démarrage de l'interface. */
export interface BootSnapshot {
  readonly apiKey: ApiKeyStatus;
  readonly activeProfile: ActiveProfile | null;
  readonly profiles: readonly ProfileSummary[];
  readonly shortcut: EmergencyShortcutStatus;
}

export type AppAction =
  | { readonly type: "bootStarted" }
  | { readonly type: "booted"; readonly snapshot: BootSnapshot }
  | { readonly type: "bootFailed"; readonly error: unknown }
  | { readonly type: "apiKeySaved" }
  | { readonly type: "apiKeySkipped" }
  | { readonly type: "apiKeyDeleted" }
  | { readonly type: "generalSettingsOpened" }
  | { readonly type: "generalSettingsClosed" }
  | { readonly type: "profilesLoaded"; readonly profiles: readonly ProfileSummary[] }
  | { readonly type: "profileCreated"; readonly profile: ProfileSummary }
  | { readonly type: "profileUnlocked"; readonly profile: ActiveProfile }
  | { readonly type: "profileLocked" }
  | { readonly type: "viewChanged"; readonly view: MainView }
  /** NEXUS a besoin de la conversation (demande d'accord, écoute) pendant les réglages. */
  | { readonly type: "conversationNeeded" }
  | { readonly type: "activeProfileRenamed"; readonly displayName: string }
  | { readonly type: "activePinChanged"; readonly hasPin: boolean }
  | { readonly type: "profilePinReset"; readonly id: string }
  | { readonly type: "shortcutChecked"; readonly registered: boolean | null }
  | { readonly type: "speechChecked"; readonly failure: IpcErrorCode | null }
  | { readonly type: "microphoneChanged"; readonly open: boolean };

export const INITIAL_APP_STATE: AppState = {
  screen: { name: "boot" },
  profiles: [],
  activeProfile: null,
  apiKeyConfigured: false,
  shortcutRegistered: true,
  speechFailure: null,
  microphoneOpen: false,
};

const MAIN_CHAT: Screen = { name: "main", view: "chat" };
const PROFILES: Screen = { name: "profiles" };

/**
 * Premier écran : la session déjà ouverte si le cœur en a une (l'interface a été rechargée),
 * la saisie de la clé au tout premier lancement, sinon le choix du profil.
 */
export function firstScreen(snapshot: BootSnapshot): Screen {
  if (snapshot.activeProfile !== null) return MAIN_CHAT;
  if (!snapshot.apiKey.configured && snapshot.profiles.length === 0) {
    return { name: "apiKeySetup" };
  }
  return PROFILES;
}

function booted(snapshot: BootSnapshot): AppState {
  return {
    screen: firstScreen(snapshot),
    profiles: snapshot.profiles,
    activeProfile: snapshot.activeProfile,
    apiKeyConfigured: snapshot.apiKey.configured,
    shortcutRegistered: snapshot.shortcut.registered,
    speechFailure: null,
    microphoneOpen: false,
  };
}

/** La clé s'enregistre ; l'écran ne change que si l'on attendait encore sur sa saisie. */
function apiKeySaved(state: AppState): AppState {
  const screen = state.screen.name === "apiKeySetup" ? PROFILES : state.screen;
  return { ...state, apiKeyConfigured: true, screen };
}

/** Les paramètres généraux ne s'ouvrent que du choix du profil, jamais par-dessus un profil ouvert. */
function openGeneralSettings(state: AppState): AppState {
  return state.screen.name === "profiles"
    ? { ...state, screen: { name: "generalSettings" } }
    : state;
}

function closeGeneralSettings(state: AppState): AppState {
  return state.screen.name === "generalSettings" ? { ...state, screen: PROFILES } : state;
}

function withProfile(
  profiles: readonly ProfileSummary[],
  profile: ProfileSummary,
): readonly ProfileSummary[] {
  return [...profiles.filter((known) => known.id !== profile.id), profile];
}

/** Le nouveau nom s'affiche partout : en-tête de l'écran principal et carte du profil. */
function renameActive(state: AppState, displayName: string): AppState {
  const active = state.activeProfile;
  if (active === null) return state;
  return {
    ...state,
    activeProfile: { ...active, displayName },
    profiles: state.profiles.map((profile) =>
      profile.id === active.id ? { ...profile, displayName } : profile,
    ),
  };
}

/** PIN posé ou retiré par le profil ouvert : ses réglages et sa carte le montrent. */
function changeActivePin(state: AppState, hasPin: boolean): AppState {
  const active = state.activeProfile;
  if (active === null) return state;
  return {
    ...state,
    activeProfile: { ...active, hasPin },
    profiles: withPin(state.profiles, active.id, hasPin),
  };
}

function withPin(
  profiles: readonly ProfileSummary[],
  id: string,
  hasPin: boolean,
): readonly ProfileSummary[] {
  return profiles.map((profile) => (profile.id === id ? { ...profile, hasPin } : profile));
}

/** Le cœur refuse qu'un profil réinitialise son propre PIN : l'état ne le montre pas non plus. */
function resetOtherPin(state: AppState, id: string): AppState {
  if (state.activeProfile?.id === id) return state;
  return { ...state, profiles: withPin(state.profiles, id, false) };
}

function changeView(state: AppState, view: MainView): AppState {
  return state.activeProfile === null ? state : { ...state, screen: { name: "main", view } };
}

/** Montre la conversation sans perdre les réglages en cours de modification. */
function needConversation(state: AppState): AppState {
  const { screen } = state;
  if (screen.name !== "main" || screen.view !== "settings") return state;
  return { ...state, screen: { name: "main", view: "chat", settingsSetAside: true } };
}

export function appReducer(state: AppState, action: AppAction): AppState {
  switch (action.type) {
    case "bootStarted":
      return { ...state, screen: { name: "boot" } };
    case "booted":
      return booted(action.snapshot);
    case "bootFailed":
      return { ...state, screen: { name: "bootFailed", error: action.error } };
    case "apiKeySaved":
      return apiKeySaved(state);
    case "apiKeySkipped":
      return { ...state, screen: PROFILES };
    case "apiKeyDeleted":
      return { ...state, apiKeyConfigured: false };
    case "generalSettingsOpened":
      return openGeneralSettings(state);
    case "generalSettingsClosed":
      return closeGeneralSettings(state);
    case "profilesLoaded":
      return { ...state, profiles: action.profiles };
    case "profileCreated":
      return { ...state, profiles: withProfile(state.profiles, action.profile) };
    case "profileUnlocked":
      return { ...state, activeProfile: action.profile, screen: MAIN_CHAT };
    case "profileLocked":
      return { ...state, activeProfile: null, screen: PROFILES, speechFailure: null };
    case "viewChanged":
      return changeView(state, action.view);
    case "conversationNeeded":
      return needConversation(state);
    case "activeProfileRenamed":
      return renameActive(state, action.displayName);
    case "activePinChanged":
      return changeActivePin(state, action.hasPin);
    case "profilePinReset":
      return resetOtherPin(state, action.id);
    case "shortcutChecked":
      return { ...state, shortcutRegistered: action.registered };
    case "speechChecked":
      return { ...state, speechFailure: action.failure };
    case "microphoneChanged":
      return { ...state, microphoneOpen: action.open };
  }
}
