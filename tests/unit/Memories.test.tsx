import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import type { Memory } from "../../src/types/Ipc.types";
import { answer, type Handler, reject } from "./support/mockBackend";
import { argsOf, openSettings, showSettings } from "./support/profileSettingsScreen";

afterEach(() => {
  cleanup();
  clearMocks();
});

const TEA: Memory = {
  id: 1,
  content: "Maman préfère le thé",
  updatedAt: "2026-12-20T09:00:00Z",
  writer: "conversation",
  outside: ["web"],
  group: null,
};
const TUESDAY: Memory = {
  ...TEA,
  id: 2,
  content: "Le dentiste est mardi",
  outside: [],
  group: 0,
};
const THURSDAY: Memory = { ...TUESDAY, id: 3, content: "Le dentiste est jeudi" };

/** Réglages ouverts sur la section des souvenirs, une fois lue. */
async function memoriesShown(
  memories: readonly Memory[],
  overrides: Readonly<Record<string, Handler>> = {},
) {
  const { calls, user } = openSettings({
    [IPC_COMMANDS.memories]: answer(memories),
    ...overrides,
  });
  render(<App />);
  await showSettings(user);
  const section = await screen.findByRole("group", { name: "Souvenirs" });
  return { calls, user, section };
}

describe("MemorySettings", () => {
  it("should say where a memory comes from when it is listed", async () => {
    // Act
    await memoriesShown([TEA]);

    // Assert
    expect(
      screen.getByText(
        "Retenu dans une conversation le 20 décembre 2026, après lecture : page web",
      ),
    ).toBeTruthy();
  });

  it("should say the origin is unknown when the memory is old", async () => {
    // Act
    await memoriesShown([{ ...TEA, writer: null, outside: [] }]);

    // Assert
    expect(screen.getByText(/provenance inconnue/u)).toBeTruthy();
  });

  it("should find a memory when its accents are not typed", async () => {
    // Arrange
    const { user } = await memoriesShown([TEA, { ...TEA, id: 9, content: "Code du portail" }]);

    // Act
    await user.type(screen.getByLabelText("Chercher un souvenir"), "the prefere");

    // Assert
    expect(screen.getByText(TEA.content)).toBeTruthy();
    expect(screen.queryByText("Code du portail")).toBeNull();
  });

  it("should put lookalikes together when several memories look alike", async () => {
    // Act
    await memoriesShown([TUESDAY, TEA, THURSDAY]);

    // Assert
    const lists = screen.getByRole("group", { name: "Souvenirs" }).querySelectorAll("ul");
    expect([...lists].map((list) => list.children.length)).toEqual([2, 1]);
  });

  it("should show an ordinary list when the search leaves one lookalike", async () => {
    // Arrange
    const { user } = await memoriesShown([TUESDAY, THURSDAY]);

    // Act
    await user.type(screen.getByLabelText("Chercher un souvenir"), "jeudi");

    // Assert
    expect(screen.queryByText(/se ressemblent/u)).toBeNull();
    expect(screen.getByText(THURSDAY.content)).toBeTruthy();
  });

  it("should send the shown text when a memory is corrected", async () => {
    // Arrange
    const fixed: Memory = { ...TEA, content: "Maman préfère le café", writer: "user", outside: [] };
    const { calls, user, section } = await memoriesShown([TEA], {
      [IPC_COMMANDS.correctMemory]: answer([fixed]),
    });
    await user.click(screen.getByRole("button", { name: /^Corriger/u }));
    const field = screen.getByLabelText("Texte du souvenir");

    // Act
    await user.clear(field);
    await user.type(field, "Maman préfère{Enter}le café");
    await user.click(within(section).getByRole("button", { name: "Enregistrer" }));

    // Assert
    expect(await screen.findByText("Souvenir corrigé.")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.correctMemory)).toEqual([
      { id: 1, shown: TEA.content, content: fixed.content },
    ]);
    expect(document.activeElement).toBe(section);
  });

  it("should refuse an empty text when a memory is corrected", async () => {
    // Arrange
    const { calls, user, section } = await memoriesShown([TEA]);
    await user.click(screen.getByRole("button", { name: /^Corriger/u }));
    await user.clear(screen.getByLabelText("Texte du souvenir"));

    // Act
    await user.click(within(section).getByRole("button", { name: "Enregistrer" }));

    // Assert
    expect(screen.getByText(/Écris le souvenir/u)).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.correctMemory)).toEqual([]);
  });

  it("should forget nothing when the question is not confirmed", async () => {
    // Arrange
    const { calls, user, section } = await memoriesShown([TEA]);
    await user.click(screen.getByRole("button", { name: /^Oublier/u }));

    // Act
    await user.click(within(section).getByRole("button", { name: "Annuler" }));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.forgetMemory)).toEqual([]);
    expect(document.activeElement?.textContent).toBe("Corriger");
  });

  it("should remove the memory when forgetting is confirmed", async () => {
    // Arrange
    const { calls, user } = await memoriesShown([TEA], {
      [IPC_COMMANDS.forgetMemory]: answer([]),
    });
    await user.click(screen.getByRole("button", { name: /^Oublier/u }));

    // Act
    await user.click(screen.getByRole("button", { name: "Oui, oublier" }));

    // Assert
    expect(await screen.findByText("Souvenir oublié.")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.forgetMemory)).toEqual([{ id: 1, shown: TEA.content }]);
    expect(screen.queryByText(TEA.content)).toBeNull();
  });

  it("should offer to read again when the memory changed meanwhile", async () => {
    // Arrange
    const { user } = await memoriesShown([TEA], {
      [IPC_COMMANDS.forgetMemory]: reject({ code: "MEMORY_CHANGED" }),
    });
    await user.click(screen.getByRole("button", { name: /^Oublier/u }));

    // Act
    await user.click(screen.getByRole("button", { name: "Oui, oublier" }));

    // Assert
    expect(await screen.findByText(/a changé entre-temps/u)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Relire les souvenirs" })).toBeTruthy();
  });
});
