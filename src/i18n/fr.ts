/**
 * Textes de l'interface. Le français est la langue de référence (addendum Rust de CLAUDE.md).
 * Version 1 du 2026-12-16.
 */
export const fr = {
  "app.header.title": "NEXUS",
  "app.status.foundations": "Les fondations sont en place. Le cerveau arrive en phase 1.",
  "app.version.loading": "Lecture de la version…",
  "app.version.ready": "Version {version}",
  "app.version.error": "Version indisponible",
} as const;

export type TranslationKey = keyof typeof fr;
