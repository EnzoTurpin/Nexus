// Empreinte de la bibliothèque de voix que `sherpa-onnx-sys` télécharge pendant la compilation.
// Son script ne la vérifie pas : l'installateur ne sort que si l'archive est celle attendue.
import { createHash } from "node:crypto";

export const VOICE_LIBRARY_ARCHIVE = "sherpa-onnx-v2.0.4-win-x64-static-MT-Release-lib.tar.bz2";

/** Empreinte publiée par GitHub pour cette version ; à changer avec la version de `sherpa-onnx`. */
export const VOICE_LIBRARY_SHA256 =
  "e20324f24f74efd6977b7b17bd21f0304e019c49f57f03fc81b40302c29a2be3";

/**
 * @param {Uint8Array} archive
 * @returns {boolean}
 */
export function isExpectedVoiceLibrary(archive) {
  return createHash("sha256").update(archive).digest("hex") === VOICE_LIBRARY_SHA256;
}
