import { app } from "./fr/app";
import { confirmation } from "./fr/confirmation";
import { conversation } from "./fr/conversation";
import { ipc } from "./fr/ipc";
import { main } from "./fr/main";
import { onboarding } from "./fr/onboarding";
import { profiles } from "./fr/profiles";
import { settings } from "./fr/settings";
import { tools } from "./fr/tools";

/**
 * Textes de l'interface, regroupés par module dans `src/i18n/fr/`. Le français est la langue de
 * référence (addendum Rust de CLAUDE.md).
 * Version 8 du 2026-12-21 : paramètres généraux.
 */
export const fr = {
  ...app,
  ...onboarding,
  ...profiles,
  ...settings,
  ...main,
  ...conversation,
  ...confirmation,
  ...tools,
  ...ipc,
} as const;

export type TranslationKey = keyof typeof fr;
