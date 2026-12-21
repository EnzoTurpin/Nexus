import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { appBackend } from "./support/appBackend";
import { answer, mockBackend, reject } from "./support/mockBackend";

afterEach(() => {
  cleanup();
  clearMocks();
});

const KEY = `sk-ant-${"x".repeat(24)}`;

function firstLaunch(overrides = {}) {
  return mockBackend(
    appBackend({
      [IPC_COMMANDS.apiKeyStatus]: answer({ configured: false }),
      [IPC_COMMANDS.listProfiles]: answer([]),
      [IPC_COMMANDS.setApiKey]: answer(null),
      ...overrides,
    }),
  );
}

async function typeKey(key: string) {
  const user = userEvent.setup();
  await user.type(await screen.findByLabelText("Clé d'API"), key);
  return user;
}

describe("ApiKeySetup", () => {
  it("should refuse a malformed key without calling the backend", async () => {
    // Arrange
    const calls = firstLaunch();
    render(<App />);
    const user = await typeKey("pas-une-cle");

    // Act
    await user.click(screen.getByRole("button", { name: "Enregistrer la clé" }));

    // Assert
    expect(screen.getByRole("alert").textContent).toBe(
      "Cette clé ne ressemble pas à une clé d'API Anthropic.",
    );
    expect(calls.some((call) => call.command === IPC_COMMANDS.setApiKey)).toBe(false);
  });

  it("should send the trimmed key without PIN when saving", async () => {
    // Arrange
    const calls = firstLaunch();
    render(<App />);
    const user = await typeKey(`  ${KEY} `);

    // Act
    await user.click(screen.getByRole("button", { name: "Enregistrer la clé" }));

    // Assert
    expect(calls.find((call) => call.command === IPC_COMMANDS.setApiKey)?.args).toEqual({
      key: KEY,
      pin: null,
    });
  });

  it("should open the first profile creation when the key is saved", async () => {
    // Arrange
    firstLaunch();
    render(<App />);
    const user = await typeKey(KEY);

    // Act
    await user.click(screen.getByRole("button", { name: "Enregistrer la clé" }));

    // Assert
    expect(await screen.findByRole("heading", { name: "Crée ton profil" })).toBeTruthy();
  });

  it("should empty the field when the key has been sent", async () => {
    // Arrange
    firstLaunch({ [IPC_COMMANDS.setApiKey]: reject({ code: "KEYRING_UNAVAILABLE" }) });
    render(<App />);
    const user = await typeKey(KEY);

    // Act
    await user.click(screen.getByRole("button", { name: "Enregistrer la clé" }));

    // Assert
    expect(
      await screen.findByText("Le Gestionnaire d'identifiants Windows ne répond pas."),
    ).toBeTruthy();
    expect(screen.getByLabelText<HTMLInputElement>("Clé d'API").value).toBe("");
  });

  it("should go to the profile creation without key when later is chosen", async () => {
    // Arrange
    firstLaunch();
    render(<App />);
    const user = userEvent.setup();

    // Act
    await user.click(await screen.findByRole("button", { name: "Plus tard" }));

    // Assert
    expect(await screen.findByRole("heading", { name: "Crée ton profil" })).toBeTruthy();
  });
});
