import { app } from "./fr/app";
import { ipc } from "./fr/ipc";
import { tools } from "./fr/tools";

/**
 * Textes de l'interface, regroupés par module dans `src/i18n/fr/`. Le français est la langue de
 * référence (addendum Rust de CLAUDE.md).
 * Version 3 du 2026-12-21 : découpage par module, textes du démarrage et de l'arrêt d'urgence.
 */
export const fr = { ...app, ...tools, ...ipc } as const;

export type TranslationKey = keyof typeof fr;
