import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { appBackend } from "./support/appBackend";
import { MAMAN, MELVYN } from "./support/fixtures";
import { answer, type Handler, mockBackend, reject } from "./support/mockBackend";

afterEach(() => {
  cleanup();
  clearMocks();
});

const COPIES = [
  { place: "computer", installation: null, day: "2026-12-24" },
  { place: "folder", installation: null, day: "2026-12-23" },
  { place: "folder", installation: "0123456789abcdef", day: "2026-12-22" },
];

/** Paramètres ouverts, avec le profil `name` choisi pour une restauration. */
async function chooseProfile(name: string, overrides: Readonly<Record<string, Handler>> = {}) {
  const calls = mockBackend(
    appBackend({
      [IPC_COMMANDS.profileBackups]: answer(COPIES),
      [IPC_COMMANDS.restoreProfile]: answer(null),
      ...overrides,
    }),
  );
  render(<App />);
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "Paramètres" }));
  const section = within(screen.getByRole("region", { name: "Restaurer un profil" }));
  await user.selectOptions(section.getByLabelText("Profil"), name);
  return { calls, user, section };
}

describe("RestoreSettings", () => {
  it("should list the copies when a profile is chosen", async () => {
    // Act
    const { section } = await chooseProfile(MAMAN.displayName);

    // Assert
    const list = await section.findByLabelText("Copie");
    expect(
      within(list)
        .getAllByRole("option")
        .map((option) => option.textContent),
    ).toEqual([
      "24 décembre 2026, sur ce PC",
      "23 décembre 2026, dans le dossier choisi",
      "22 décembre 2026, dans le dossier choisi (autre PC ou ancienne installation)",
    ]);
  });

  it("should say so when the profile has no copy", async () => {
    // Act
    const { section } = await chooseProfile(MAMAN.displayName, {
      [IPC_COMMANDS.profileBackups]: answer([]),
    });

    // Assert
    expect(await section.findByText("Aucune copie de ce profil pour l'instant.")).toBeTruthy();
  });

  it("should send the chosen copy and PIN when restoring", async () => {
    // Arrange
    const { calls, user, section } = await chooseProfile(MAMAN.displayName);
    await user.selectOptions(await section.findByLabelText("Copie"), "1");
    await user.type(section.getByLabelText(/Code PIN de/), "4821");

    // Act
    await user.click(section.getByRole("button", { name: /^Restaurer/ }));

    // Assert
    const sent = calls.find((call) => call.command === IPC_COMMANDS.restoreProfile);
    expect(sent?.args).toEqual({ id: MAMAN.id, copy: COPIES[1], pin: "4821" });
  });

  it("should not ask for a PIN when the profile has none", async () => {
    // Act
    const { section } = await chooseProfile(MELVYN.displayName);

    // Assert
    await section.findByLabelText("Copie");
    expect(section.queryByLabelText(/Code PIN de/)).toBeNull();
  });

  it("should announce the result when the profile is restored", async () => {
    // Arrange
    const { user, section } = await chooseProfile(MELVYN.displayName);

    // Act
    await user.click(await section.findByRole("button", { name: /^Restaurer/ }));

    // Assert
    expect(await section.findByText(/est revenu à la copie du 24 décembre 2026/)).toBeTruthy();
  });

  it("should empty the PIN and say why when it is rejected", async () => {
    // Arrange
    const { user, section } = await chooseProfile(MAMAN.displayName, {
      [IPC_COMMANDS.restoreProfile]: reject({ code: "PIN_REJECTED" }),
    });
    await user.type(await section.findByLabelText(/Code PIN de/), "0000");

    // Act
    await user.click(section.getByRole("button", { name: /^Restaurer/ }));

    // Assert
    expect(await section.findByText("Code PIN incorrect.")).toBeTruthy();
    expect(section.getByLabelText<HTMLInputElement>(/Code PIN de/).value).toBe("");
  });
});
