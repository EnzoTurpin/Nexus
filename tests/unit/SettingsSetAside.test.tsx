import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { typeMessage } from "./support/conversationScreen";
import { answer, type Handler } from "./support/mockBackend";
import { USAGE } from "./support/fixtures";
import { openSettings, showSettings, WITH_PIN } from "./support/profileSettingsScreen";
import { heldTurn } from "./support/turnStream";

afterEach(() => {
  cleanup();
  clearMocks();
});

const FORGET = {
  kind: "confirmationRequested",
  id: 7,
  tool: "forget_memory",
  capability: "memory",
  risk: "sensitive",
  action: "tools.memory.forget",
  detail: "Maman aime le thé",
  expiresInSeconds: 120,
};

const NAME = "Nom affiché";

/** Réglages ouverts pendant un tour, dont le test fait arriver la demande d'accord. */
async function settingsDuringTurn(overrides: Readonly<Record<string, Handler>> = {}) {
  const turn = heldTurn();
  openSettings({
    ...WITH_PIN,
    [IPC_COMMANDS.sendMessage]: turn.handler,
    [IPC_COMMANDS.answerConfirmation]: answer(null),
    ...overrides,
  });
  render(<App />);
  const { user } = await typeMessage("Oublie ça");
  await user.keyboard("{Enter}");
  await showSettings(user);
  await screen.findByLabelText(NAME);
  return { turn, user };
}

/** Fait arriver puis fermer la demande, et revient aux réglages. */
async function interrupt({ turn, user }: Awaited<ReturnType<typeof settingsDuringTurn>>) {
  act(() => {
    turn.emit([FORGET]);
  });
  act(() => {
    turn.emit([{ kind: "confirmationClosed", id: 7, reason: "answered" }]);
  });
  await showSettings(user);
}

function pinFields(): HTMLInputElement[] {
  return Array.from(document.querySelectorAll<HTMLInputElement>("input[type=password]"));
}

describe("Settings set aside by a confirmation", () => {
  it("should show the conversation when a confirmation arrives", async () => {
    // Arrange
    const { turn } = await settingsDuringTurn();

    // Act
    act(() => {
      turn.emit([FORGET]);
    });

    // Assert
    expect(screen.getByRole("alertdialog")).toBeTruthy();
    expect(screen.queryByLabelText(NAME)?.closest("[hidden]")).toBeTruthy();
  });

  it("should keep the unsaved name when the settings are shown again", async () => {
    // Arrange
    const opened = await settingsDuringTurn();
    await opened.user.type(screen.getByLabelText(NAME), " junior");

    // Act
    await interrupt(opened);

    // Assert
    expect(screen.getByLabelText(NAME)).toHaveProperty("value", "Melvyn junior");
  });

  it("should empty every PIN field when the settings are set aside", async () => {
    // Arrange
    const opened = await settingsDuringTurn();
    for (const field of pinFields()) await opened.user.type(field, "1234");

    // Act
    await interrupt(opened);

    // Assert
    expect(new Set(pinFields().map((field) => field.value))).toEqual(new Set([""]));
  });

  it("should show the new spend when the settings are shown again", async () => {
    // Arrange
    let spent = USAGE.spentMicros;
    const opened = await settingsDuringTurn({
      [IPC_COMMANDS.monthlyUsage]: () => ({ ...USAGE, spentMicros: spent }),
    });
    const before = document.querySelector(".profile-settings__spent")?.textContent;
    spent += 1_000_000;

    // Act
    await interrupt(opened);

    // Assert
    await waitFor(() => {
      expect(document.querySelector(".profile-settings__spent")?.textContent).not.toBe(before);
    });
  });

  it("should tell the PIN was removed when the answer comes while set aside", async () => {
    // Arrange
    let finish: (value: null) => void = () => undefined;
    const opened = await settingsDuringTurn({
      [IPC_COMMANDS.clearPin]: () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    });
    const form = screen.getByRole("form", { name: "Retirer le code PIN" });
    await opened.user.type(within(form).getByLabelText("Ton code PIN, pour le retirer"), "1234");
    await opened.user.click(within(form).getByRole("button", { name: "Retirer mon code PIN" }));

    // Act
    await interrupt(opened);
    finish(null);

    // Assert
    expect(await screen.findByText("Code PIN retiré.")).toBeTruthy();
  });

  it("should forget the draft when the user leaves the settings", async () => {
    // Arrange
    const { user } = await settingsDuringTurn();
    await user.type(screen.getByLabelText(NAME), " junior");

    // Act
    await user.click(screen.getByRole("button", { name: "Retour à la conversation" }));
    await showSettings(user);

    // Assert
    expect(await screen.findByLabelText(NAME)).toHaveProperty("value", "Melvyn");
  });
});
