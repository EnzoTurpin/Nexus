import type {
  ActiveProfile,
  ApiKeyStatus,
  EmergencyShortcutStatus,
  ProfileSummary,
} from "../types/Ipc.types";

export type MainView = "chat" | "settings";

/** Écran affiché ; `main` n'existe qu'avec un profil déverrouillé. */
export type Screen =
  | { readonly name: "boot" }
  | { readonly name: "bootFailed"; readonly error: unknown }
  | { readonly name: "apiKeySetup" }
  | { readonly name: "profiles" }
  | { readonly name: "main"; readonly view: MainView };

export interface AppState {
  readonly screen: Screen;
  readonly profiles: readonly ProfileSummary[];
  readonly activeProfile: ActiveProfile | null;
  readonly apiKeyConfigured: boolean;
  /** Faux quand une autre application a pris Ctrl+Alt+Échap. */
  readonly shortcutRegistered: boolean;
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
  | { readonly type: "profilesLoaded"; readonly profiles: readonly ProfileSummary[] }
  | { readonly type: "profileUnlocked"; readonly profile: ActiveProfile }
  | { readonly type: "profileLocked" }
  | { readonly type: "viewChanged"; readonly view: MainView }
  | { readonly type: "shortcutChecked"; readonly registered: boolean };

export const INITIAL_APP_STATE: AppState = {
  screen: { name: "boot" },
  profiles: [],
  activeProfile: null,
  apiKeyConfigured: false,
  shortcutRegistered: true,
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
  };
}

function changeView(state: AppState, view: MainView): AppState {
  return state.activeProfile === null ? state : { ...state, screen: { name: "main", view } };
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
      return { ...state, apiKeyConfigured: true, screen: PROFILES };
    case "apiKeySkipped":
      return { ...state, screen: PROFILES };
    case "profilesLoaded":
      return { ...state, profiles: action.profiles };
    case "profileUnlocked":
      return { ...state, activeProfile: action.profile, screen: MAIN_CHAT };
    case "profileLocked":
      return { ...state, activeProfile: null, screen: PROFILES };
    case "viewChanged":
      return changeView(state, action.view);
    case "shortcutChecked":
      return { ...state, shortcutRegistered: action.registered };
  }
}
