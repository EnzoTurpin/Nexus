import { mockIPC } from "@tauri-apps/api/mocks";
import type { InvokeArgs } from "@tauri-apps/api/core";

export type Handler = (args: InvokeArgs | undefined) => unknown;

export interface RecordedCall {
  readonly command: string;
  readonly args: InvokeArgs | undefined;
}

/**
 * Simule le cœur Rust : chaque commande sans réponse prévue est rejetée en `INTERNAL`. Les
 * événements sont simulés aussi (`emit` de `@tauri-apps/api/event`), sauf avec `events: false` :
 * l'abonnement passe alors par les commandes, donc échoue. Rend la liste des appels.
 */
export function mockBackend(
  handlers: Readonly<Record<string, Handler>>,
  { events = true }: { readonly events?: boolean } = {},
): RecordedCall[] {
  const calls: RecordedCall[] = [];
  mockIPC(
    (command, args) => {
      calls.push({ command, args });
      const handler = handlers[command];
      return handler === undefined ? contractRejection({ code: "INTERNAL" }) : handler(args);
    },
    { shouldMockEvents: events },
  );
  return calls;
}

/** Réponse constante. */
export function answer(value: unknown): Handler {
  return () => value;
}

/**
 * Rejet tel que Tauri le produit : un objet `{ code }`, pas une `Error`, comme le cœur le
 * sérialise (`crates/nexus-session/src/ipc/error.rs`).
 */
export function contractRejection(error: unknown): Promise<never> {
  // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors -- forme du contrat IPC
  return Promise.reject(error);
}

/** Commande rejetée au format du contrat IPC. */
export function reject(error: unknown): Handler {
  return () => contractRejection(error);
}
