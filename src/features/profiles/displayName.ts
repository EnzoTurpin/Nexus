/** Longueur du nom affiché côté cœur (`crates/nexus-core/src/profile.rs`). */
const MAX_NAME_CHARS = 40;

/** Nom de 1 à 40 caractères une fois rogné ; le cœur vérifie le reste (alphabet, noms semblables). */
export function hasDisplayNameLength(name: string): boolean {
  const length = Array.from(name.trim()).length;
  return length > 0 && length <= MAX_NAME_CHARS;
}
