// Construit l'installateur de NEXUS (tauri build) sans laisser les chemins de la machine de
// build dans le binaire. Les arguments sont transmis à tauri build.
import { spawnSync } from "node:child_process";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

import { remapPathFlags } from "./remap-path-flags.mjs";

const workspaceRoot = resolve(import.meta.dirname, "..");
const cargoHome = process.env.CARGO_HOME ?? join(homedir(), ".cargo");
const tauriCli = join(workspaceRoot, "node_modules", "@tauri-apps", "cli", "tauri.js");

if (process.env.RUSTFLAGS || process.env.CARGO_ENCODED_RUSTFLAGS) {
  console.warn("RUSTFLAGS est défini : il est remplacé par les options de build-release.");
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
process.exit(result.status ?? 1);
