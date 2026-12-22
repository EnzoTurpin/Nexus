import { clearMocks } from "@tauri-apps/api/mocks";
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { commandsSent, NEVER, openProfile } from "./support/conversationScreen";
import { answer, reject } from "./support/mockBackend";

afterEach(() => {
  cleanup();
  clearMocks();
});

const TEA = { id: 1, text: "boire un thé", dueAt: "2026-12-22T08:00:00Z" };
const PLANTS = { id: 2, text: "arroser les plantes", dueAt: "2026-12-22T09:30:00Z" };
const NONE = { total: 0, reminders: [] };
const BOTH = { total: 2, reminders: [PLANTS, TEA] };

function focusWindow() {
  act(() => {
    window.dispatchEvent(new Event("focus"));
  });
}

describe("MissedRemindersNotice", () => {
  it("should show each text and due time when reminders were missed", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.missedReminders]: answer(BOTH) });

    // Act
    render(<App />);

    // Assert
    await screen.findByText(/Tu as manqué 2 rappels\./);
    expect(screen.getByText("22 décembre 2026 à 10:30 : arroser les plantes")).toBeTruthy();
    expect(screen.getByText("22 décembre 2026 à 09:00 : boire un thé")).toBeTruthy();
  });

  it("should stay hidden when nothing was missed", async () => {
    // Arrange
    openProfile();

    // Act
    render(<App />);

    // Assert
    await screen.findByText("Aucun message pour l'instant.");
    expect(screen.queryByRole("button", { name: "J'ai vu" })).toBeNull();
  });

  it("should say how many are shown when the total is larger", async () => {
    // Arrange
    openProfile({ [IPC_COMMANDS.missedReminders]: answer({ ...BOTH, total: 25 }) });

    // Act
    render(<App />);

    // Assert
    const text = /Tu as manqué 25 rappels\. Voici les 2 plus récents\./;
    expect(await screen.findByText(text)).toBeTruthy();
  });

  it("should send the shown reminders and disappear when acknowledged", async () => {
    // Arrange
    const calls = openProfile({
      [IPC_COMMANDS.missedReminders]: answer(BOTH),
      [IPC_COMMANDS.acknowledgeMissedReminders]: answer(NONE),
    });
    render(<App />);

    // Act
    await userEvent.click(await screen.findByRole("button", { name: "J'ai vu" }));

    // Assert
    await waitFor(() => {
      expect(screen.queryByText("22 décembre 2026 à 09:00 : boire un thé")).toBeNull();
    });
    const sent = calls.find((call) => call.command === IPC_COMMANDS.acknowledgeMissedReminders);
    expect(sent?.args).toEqual({ profile: "melvyn", ids: [2, 1] });
  });

  it("should stay visible with the error when acknowledging fails", async () => {
    // Arrange
    openProfile({
      [IPC_COMMANDS.missedReminders]: answer(BOTH),
      [IPC_COMMANDS.acknowledgeMissedReminders]: reject({ code: "STORAGE" }),
    });
    render(<App />);

    // Act
    await userEvent.click(await screen.findByRole("button", { name: "J'ai vu" }));

    // Assert
    expect(await screen.findByText("Erreur d'enregistrement des données.")).toBeTruthy();
    expect(screen.getByRole("button", { name: "J'ai vu" })).toBeTruthy();
  });

  it("should appear when a reminder was missed before the window regains focus", async () => {
    // Arrange
    const replies = [NONE, { total: 1, reminders: [TEA] }];
    openProfile({ [IPC_COMMANDS.missedReminders]: () => replies.shift() });
    render(<App />);
    await screen.findByText("Aucun message pour l'instant.");

    // Act
    focusWindow();

    // Assert
    expect(await screen.findByText(/Tu as manqué un rappel\./)).toBeTruthy();
  });

  it("should not read again when the window regains focus while acknowledging", async () => {
    // Arrange
    const calls = openProfile({
      [IPC_COMMANDS.missedReminders]: answer(BOTH),
      [IPC_COMMANDS.acknowledgeMissedReminders]: NEVER,
    });
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: "J'ai vu" }));

    // Act
    focusWindow();

    // Assert
    expect(commandsSent(calls, IPC_COMMANDS.missedReminders)).toBe(1);
  });

  it("should show the next reminders and keep the focus when some remain", async () => {
    // Arrange
    openProfile({
      [IPC_COMMANDS.missedReminders]: answer({ total: 2, reminders: [PLANTS] }),
      [IPC_COMMANDS.acknowledgeMissedReminders]: answer({ total: 1, reminders: [TEA] }),
    });
    render(<App />);

    // Act
    await userEvent.click(await screen.findByRole("button", { name: "J'ai vu" }));

    // Assert
    expect(await screen.findByText("22 décembre 2026 à 09:00 : boire un thé")).toBeTruthy();
    expect(document.activeElement?.textContent).toBe("J'ai vu");
  });

  it("should return the focus to the screen when the notice disappears", async () => {
    // Arrange
    openProfile({
      [IPC_COMMANDS.missedReminders]: answer(BOTH),
      [IPC_COMMANDS.acknowledgeMissedReminders]: answer(NONE),
    });
    render(<App />);

    // Act
    await userEvent.click(await screen.findByRole("button", { name: "J'ai vu" }));

    // Assert
    await waitFor(() => {
      expect(document.activeElement?.hasAttribute("data-focus-return")).toBe(true);
    });
  });

  it("should ignore a slow read when it ends after the acknowledgement", async () => {
    // Arrange
    let endSlowRead: (value: unknown) => void = () => undefined;
    const slowRead = new Promise((resolve) => {
      endSlowRead = resolve;
    });
    const replies: unknown[] = [BOTH, slowRead];
    openProfile({
      [IPC_COMMANDS.missedReminders]: () => replies.shift(),
      [IPC_COMMANDS.acknowledgeMissedReminders]: answer(NONE),
    });
    render(<App />);
    const button = await screen.findByRole("button", { name: "J'ai vu" });
    focusWindow();
    await userEvent.click(button);

    // Act
    await act(async () => {
      endSlowRead(BOTH);
      await slowRead;
    });

    // Assert
    expect(screen.queryByRole("button", { name: "J'ai vu" })).toBeNull();
  });

  it("should remove the texts when no profile is open any more", async () => {
    // Arrange
    const replies = [answer(BOTH), reject({ code: "NO_ACTIVE_PROFILE" })];
    openProfile({ [IPC_COMMANDS.missedReminders]: (args) => replies.shift()?.(args) });
    render(<App />);
    await screen.findByText("22 décembre 2026 à 09:00 : boire un thé");

    // Act
    focusWindow();

    // Assert
    await waitFor(() => {
      expect(screen.queryByText("22 décembre 2026 à 09:00 : boire un thé")).toBeNull();
    });
  });
});
