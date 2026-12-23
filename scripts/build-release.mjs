// Construit l'installateur de NEXUS (tauri build) sans laisser les chemins de la machine de
// build dans le binaire. Les arguments sont transmis à tauri build.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, rmSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

import { remapPathFlags } from "./remap-path-flags.mjs";
import { isExpectedVoiceLibrary, VOICE_LIBRARY_ARCHIVE } from "./voice-library.mjs";

const workspaceRoot = resolve(import.meta.dirname, "..");
const cargoHome = process.env.CARGO_HOME ?? join(homedir(), ".cargo");
const tauriCli = join(workspaceRoot, "node_modules", "@tauri-apps", "cli", "tauri.js");

if (process.env.RUSTFLAGS || process.env.CARGO_ENCODED_RUSTFLAGS) {
  console.warn("RUSTFLAGS est défini : il est remplacé par les options de build-release.");
}

const target = process.env.CARGO_TARGET_DIR ?? join(workspaceRoot, "target");
const libraries = join(target, "sherpa-onnx-prebuilt");
const archive = join(libraries, VOICE_LIBRARY_ARCHIVE);

// Ces variables feraient lier une autre bibliothèque de voix que l'archive vérifiée plus bas.
delete process.env.SHERPA_ONNX_LIB_DIR;
delete process.env.SHERPA_ONNX_ARCHIVE_DIR;
// La bibliothèque extraite est refaite depuis l'archive : c'est elle qui est liée.
rmSync(join(libraries, VOICE_LIBRARY_ARCHIVE.replace(/\.tar\.bz2$/, "")), {
  recursive: true,
  force: true,
});
const cleaned = spawnSync("cargo", ["clean", "--release", "-p", "sherpa-onnx-sys"], {
  cwd: workspaceRoot,
  stdio: "inherit",
});
if (cleaned.status !== 0) {
  console.error("Impossible de préparer la bibliothèque de voix.");
  process.exit(1);
}

const result = spawnSync(process.execPath, [tauriCli, "build", ...process.argv.slice(2)], {
  stdio: "inherit",
  env: {
    ...process.env,
    RUSTFLAGS: "",
    CARGO_ENCODED_RUSTFLAGS: remapPathFlags({ homeDir: homedir(), cargoHome, workspaceRoot }),
  },
});

if (result.error) {
  console.error(`Impossible de lancer la CLI Tauri : ${result.error.message}`);
  process.exit(1);
}
if (result.status !== 0) process.exit(result.status ?? 1);

// Après la compilation, qui télécharge l'archive au besoin.
if (!existsSync(archive) || !isExpectedVoiceLibrary(readFileSync(archive))) {
  rmSync(join(target, "release", "bundle"), { recursive: true, force: true });
  console.error(`Bibliothèque de voix absente ou modifiée, installateur supprimé : ${archive}`);
  process.exit(1);
}
