import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { IPC_COMMANDS } from "../../../src/constants/IPC_COMMANDS";
import { ACTIVE_MELVYN } from "./fixtures";
import { appBackend } from "./appBackend";
import { answer, type Handler, mockBackend } from "./mockBackend";

/** Lecture ou tour qui ne répond jamais. */
export const NEVER: Handler = () => new Promise(() => undefined);

/** Profil de Melvyn ouvert, avec `overrides` sur le cœur simulé. */
export function openProfile(overrides: Readonly<Record<string, Handler>> = {}) {
  return mockBackend(
    appBackend({ [IPC_COMMANDS.activeProfile]: answer(ACTIVE_MELVYN), ...overrides }),
  );
}

/** Tape `text` une fois la conversation (vide) chargée. */
export async function typeMessage(text: string) {
  const user = userEvent.setup();
  const input = await screen.findByLabelText("Ton message");
  await screen.findByText("Aucun message pour l'instant.");
  await user.type(input, text);
  return { user, input };
}

/** Textes affichés dans la conversation, dans l'ordre. */
export function texts(): (string | null)[] {
  const log = screen.getByRole("list", { name: "Conversation en cours" });
  return Array.from(log.querySelectorAll(".message__text"), (node) => node.textContent);
}

/** Nombre d'appels de `command` reçus par le cœur simulé. */
export function commandsSent(calls: readonly { command: string }[], command: string): number {
  return calls.filter((call) => call.command === command).length;
}
