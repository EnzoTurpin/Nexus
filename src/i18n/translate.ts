import { fr, type TranslationKey } from "./fr";

const PLACEHOLDER = /\{(\w+)\}/g;

/**
 * Renvoie le texte de `key` en remplaçant chaque `{nom}` par `params.nom`.
 * Un paramètre manquant laisse `{nom}` visible plutôt que de disparaître sans bruit.
 */
export function t(key: TranslationKey, params: Readonly<Record<string, string>> = {}): string {
  return fr[key].replace(PLACEHOLDER, (placeholder, name: string) => params[name] ?? placeholder);
}
