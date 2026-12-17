// Fait échouer la CI quand un fichier source dépasse la limite de CLAUDE.md (500 lignes),
// au-delà de laquelle le fichier doit être découpé.
import { readdir, readFile } from "node:fs/promises";
import { extname, join } from "node:path";

const MAX_LINES = 500;
const ROOTS = ["src", "tests", "scripts", "src-tauri/src", "crates"];
const EXTENSIONS = new Set([".rs", ".ts", ".tsx", ".js", ".mjs", ".css"]);
const SKIPPED_DIRECTORIES = new Set(["node_modules", "target", "dist", "coverage"]);

function countLines(text) {
  if (text.length === 0) return 0;
  const breaks = text.split("\n").length - 1;
  // Le saut de ligne final ne commence pas une ligne de plus.
  return text.endsWith("\n") ? breaks : breaks + 1;
}

async function* sourceFiles(directory) {
  let entries;
  try {
    entries = await readdir(directory, { withFileTypes: true });
  } catch (error) {
    // Une racine absente (crate pas encore créée) n'est pas une erreur.
    if (error.code === "ENOENT") return;
    throw error;
  }
  for (const entry of entries) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) {
      if (!SKIPPED_DIRECTORIES.has(entry.name)) yield* sourceFiles(path);
    } else if (EXTENSIONS.has(extname(entry.name))) {
      yield path;
    }
  }
}

const oversized = [];
for (const root of ROOTS) {
  for await (const file of sourceFiles(root)) {
    const lineCount = countLines(await readFile(file, "utf8"));
    if (lineCount > MAX_LINES) oversized.push({ file, lineCount });
  }
}

if (oversized.length > 0) {
  for (const { file, lineCount } of oversized) {
    console.error(`${file} : ${lineCount} lignes (maximum ${MAX_LINES})`);
  }
  process.exitCode = 1;
} else {
  console.log(`Aucun fichier source ne dépasse ${MAX_LINES} lignes.`);
}
