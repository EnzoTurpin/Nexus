import js from "@eslint/js";
import prettier from "eslint-config-prettier";
import jsxA11y from "eslint-plugin-jsx-a11y-x";
import reactHooks from "eslint-plugin-react-hooks";
import { defineConfig, globalIgnores } from "eslint/config";
import tseslint from "typescript-eslint";

const IPC_BOUNDARY = "Le cœur Rust s'appelle seulement depuis src/services/.";

const NODE_GLOBALS = { console: "readonly", process: "readonly" };

export default defineConfig([
  globalIgnores(["dist/", "coverage/", "target/", "src-tauri/", "node_modules/"]),
  {
    name: "nexus/typescript",
    files: ["**/*.{ts,tsx}"],
    extends: [
      js.configs.recommended,
      tseslint.configs.strictTypeChecked,
      tseslint.configs.stylisticTypeChecked,
      reactHooks.configs.flat.recommended,
      jsxA11y.configs.strict,
    ],
    languageOptions: {
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      "no-console": "error",
      "no-restricted-syntax": [
        "error",
        {
          // Convention : le style passe par des classes (la CSP de production bloque style="" et
          // <style>, pas le CSSOM que React utilise, mais une règle unique évite le doute).
          selector: "JSXAttribute[name.name='style']",
          message: "Pas de style en ligne : passer par une classe CSS.",
        },
        {
          // Le texte du modèle, des souvenirs ou des fichiers ne devient jamais du HTML.
          selector:
            "JSXAttribute[name.name='dangerouslySetInnerHTML'], Property[key.name='dangerouslySetInnerHTML']",
          message: "Pas de HTML brut : afficher du texte.",
        },
        {
          selector:
            "MemberExpression[property.name=/^(innerHTML|outerHTML)$/], CallExpression[callee.property.name=/^(insertAdjacentHTML|write|writeln)$/]",
          message: "Pas de HTML brut : afficher du texte.",
        },
      ],
    },
  },
  {
    // CLAUDE.md : une fonction fait au plus 50 lignes. Les tests en sont exclus : un bloc
    // `describe` regroupe par nature beaucoup de cas.
    name: "nexus/function-size",
    files: ["src/**/*.{ts,tsx}"],
    rules: {
      "max-lines-per-function": ["error", { max: 50, skipBlankLines: true, skipComments: true }],
    },
  },
  {
    name: "nexus/ipc-boundary",
    files: ["src/**/*.{ts,tsx}"],
    ignores: ["src/services/**"],
    rules: {
      // Tout appel au cœur Rust passe par src/services/, qui valide les réponses.
      "no-restricted-imports": [
        "error",
        {
          paths: [{ name: "@tauri-apps/api", message: IPC_BOUNDARY }],
          patterns: [{ group: ["@tauri-apps/*", "@tauri-apps/**"], message: IPC_BOUNDARY }],
        },
      ],
      "no-restricted-globals": [
        "error",
        { name: "__TAURI_INTERNALS__", message: IPC_BOUNDARY },
        { name: "__TAURI__", message: IPC_BOUNDARY },
      ],
      "no-restricted-properties": [
        "error",
        { object: "window", property: "__TAURI_INTERNALS__", message: IPC_BOUNDARY },
        { object: "window", property: "__TAURI__", message: IPC_BOUNDARY },
      ],
    },
  },
  {
    name: "nexus/javascript",
    files: ["**/*.{js,mjs}"],
    extends: [js.configs.recommended],
    languageOptions: { globals: NODE_GLOBALS },
  },
  prettier,
]);
