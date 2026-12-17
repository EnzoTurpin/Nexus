// Options rustc qui remplacent, dans le binaire de production, les chemins de la machine de
// build (chaînes de panique, informations de débogage) par des préfixes neutres : sans elles,
// l'installateur révèle le nom du compte Windows qui l'a compilé.

/** Séparateur des options dans CARGO_ENCODED_RUSTFLAGS, qui tolère les espaces des chemins. */
export const RUSTFLAGS_SEPARATOR = "\x1f";

/**
 * Construit la valeur de CARGO_ENCODED_RUSTFLAGS.
 *
 * rustc applique la dernière règle qui correspond : le dossier personnel, le plus général, vient
 * donc en premier, et les dossiers de Cargo et du dépôt, plus précis, après lui.
 *
 * @param {{ homeDir: string, cargoHome: string, workspaceRoot: string }} paths
 * @returns {string}
 */
export function remapPathFlags({ homeDir, cargoHome, workspaceRoot }) {
  return [
    `--remap-path-prefix=${homeDir}=~`,
    `--remap-path-prefix=${cargoHome}=/cargo`,
    `--remap-path-prefix=${workspaceRoot}=/nexus`,
  ].join(RUSTFLAGS_SEPARATOR);
}
