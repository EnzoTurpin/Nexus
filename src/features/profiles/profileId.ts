// Identifiant d'un nouveau profil, dérivé de son nom (décision D14) et conforme aux règles du
// cœur (`crates/nexus-core/src/profile_id.rs`) : `[a-z0-9-]`, 32 caractères au plus, pas de
// tiret au bord, pas de nom réservé par Windows.

const MAX_LEN = 32;
const FALLBACK = "profil";
const RESERVED = /^(con|prn|aux|nul|(com|lpt)[0-9])$/;

function slug(displayName: string): string {
  return displayName
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

function fit(base: string, suffix: string): string {
  return base.slice(0, MAX_LEN - suffix.length).replace(/-+$/, "") + suffix;
}

/** Identifiant libre pour `displayName`, suffixé `-2`, `-3`… si `taken` le contient déjà. */
export function profileId(displayName: string, taken: readonly string[]): string {
  let base = slug(displayName) || FALLBACK;
  if (RESERVED.test(base)) base = `${FALLBACK}-${base}`;
  let candidate = fit(base, "");
  for (let index = 2; taken.includes(candidate); index += 1) {
    candidate = fit(base, `-${String(index)}`);
  }
  return candidate;
}

/** Initiales affichées sur la carte d'un profil : deux lettres au plus. */
export function profileInitials(displayName: string): string {
  const words = displayName.trim().split(/\s+/).filter(Boolean);
  const letters =
    words.length > 1
      ? [words[0], words[words.length - 1]].map((word) => Array.from(word ?? "")[0] ?? "")
      : Array.from(words[0] ?? "").slice(0, 2);
  return letters.join("").toUpperCase();
}
