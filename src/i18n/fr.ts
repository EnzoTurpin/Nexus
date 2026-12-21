import { app } from "./fr/app";
import { ipc } from "./fr/ipc";
import { main } from "./fr/main";
import { onboarding } from "./fr/onboarding";
import { profiles } from "./fr/profiles";
import { tools } from "./fr/tools";

/**
 * Textes de l'interface, regroupés par module dans `src/i18n/fr/`. Le français est la langue de
 * référence (addendum Rust de CLAUDE.md).
 * Version 4 du 2026-12-21 : premier lancement, profils et PIN.
 */
export const fr = { ...app, ...onboarding, ...profiles, ...main, ...tools, ...ipc } as const;

export type TranslationKey = keyof typeof fr;
