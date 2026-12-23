import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import type { HistoryRole } from "../../src/types/Ipc.types";
import { ACTIVE_MELVYN } from "./support/fixtures";
import { appBackend } from "./support/appBackend";
import { answer, type Handler, mockBackend, reject } from "./support/mockBackend";

import { argsOf } from "./support/profileSettingsScreen";

const URL = "https://example.com/a";

afterEach(() => {
  cleanup();
  clearMocks();
});

function openConversation(role: HistoryRole, openLink: Handler) {
  const entry = { seq: 0, role, at: "2026-12-23T09:15:00Z", text: `Lis ${URL}.`, truncated: false };
  return mockBackend(
    appBackend({
      [IPC_COMMANDS.activeProfile]: answer(ACTIVE_MELVYN),
      [IPC_COMMANDS.conversationHistory]: answer([entry]),
      [IPC_COMMANDS.openLink]: openLink,
    }),
  );
}

describe("addresses in a message", () => {
  it("should ask the core to open the address when clicked in a reply", async () => {
    // Arrange
    const calls = openConversation("assistant", answer(null));
    render(<App />);

    // Act
    await userEvent.setup().click(await screen.findByRole("link", { name: URL }));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.openLink)).toEqual([{ url: URL }]);
  });

  it("should ask the core to open the address when Enter is pressed on it", async () => {
    // Arrange
    const calls = openConversation("assistant", answer(null));
    render(<App />);
    (await screen.findByRole("link", { name: URL })).focus();

    // Act
    await userEvent.setup().keyboard("{Enter}");

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.openLink)).toEqual([{ url: URL }]);
  });

  it("should explain the refusal when the address was not found by a search", async () => {
    // Arrange
    openConversation("assistant", reject({ code: "UNKNOWN_LINK" }));
    render(<App />);

    // Act
    await userEvent.setup().click(await screen.findByRole("link", { name: URL }));

    // Assert
    expect((await screen.findByRole("alert")).textContent).toMatch(/trouvées par une recherche/);
  });

  it("should keep plain text when the user wrote the address", async () => {
    // Arrange
    openConversation("user", answer(null));

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText(`Lis ${URL}.`)).toBeTruthy();
    expect(screen.queryByRole("link", { name: URL })).toBeNull();
  });
});
