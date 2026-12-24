import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { IPC_COMMANDS } from "../../../src/constants/IPC_COMMANDS";
import { openProfile } from "./conversationScreen";
import { ACTIVE_MELVYN, SETTINGS, USAGE } from "./fixtures";
import { answer, type Handler } from "./mockBackend";

/** Profil de Melvyn ouvert sur ses réglages, avec `overrides` sur le cœur simulé. */
export function openSettings(overrides: Readonly<Record<string, Handler>> = {}) {
  const calls = openProfile({
    [IPC_COMMANDS.profileSettings]: answer(SETTINGS),
    [IPC_COMMANDS.monthlyUsage]: answer(USAGE),
    [IPC_COMMANDS.memories]: answer([]),
    [IPC_COMMANDS.applications]: answer([]),
    [IPC_COMMANDS.controllableApplications]: answer([]),
    [IPC_COMMANDS.refusedSites]: answer([]),
    [IPC_COMMANDS.allowedFolders]: answer([]),
    [IPC_COMMANDS.updateProfileSettings]: answer(SETTINGS),
    ...overrides,
  });
  const user = userEvent.setup();
  return { calls, user };
}

/** Melvyn protégé par un PIN, pour l'état de l'application comme pour ses réglages. */
export const WITH_PIN: Readonly<Record<string, Handler>> = {
  [IPC_COMMANDS.activeProfile]: answer({ ...ACTIVE_MELVYN, hasPin: true }),
  [IPC_COMMANDS.profileSettings]: answer({ ...SETTINGS, hasPin: true }),
};

/** Clique sur « Réglages » une fois l'écran principal affiché. */
export async function showSettings(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole("button", { name: "Réglages" }));
}

/** Arguments des appels de `command` reçus par le cœur simulé. */
export function argsOf(
  calls: readonly { command: string; args: unknown }[],
  command: string,
): unknown[] {
  return calls.filter((call) => call.command === command).map((call) => call.args);
}
