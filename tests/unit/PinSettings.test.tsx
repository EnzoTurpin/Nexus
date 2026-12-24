import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { MAMAN, MELVYN } from "./support/fixtures";
import { answer, reject } from "./support/mockBackend";
import { WITH_PIN, argsOf, openSettings, showSettings } from "./support/profileSettingsScreen";

afterEach(() => {
  cleanup();
  clearMocks();
});

const PIN_COMMANDS = {
  [IPC_COMMANDS.setPin]: answer(null),
  [IPC_COMMANDS.clearPin]: answer(null),
  [IPC_COMMANDS.resetPin]: answer(null),
};

async function pinShown(overrides = {}) {
  const opened = openSettings({ ...PIN_COMMANDS, ...overrides });
  render(<App />);
  await showSettings(opened.user);
  await screen.findByRole("heading", { name: "Code PIN" });
  return opened;
}

function field(label: string): HTMLInputElement {
  return screen.getByLabelText(label);
}

function notice(): string {
  return (
    document.querySelector(
      ".profile-settings__section[aria-labelledby='pin-settings-title'] [role='status']",
    )?.textContent ?? ""
  );
}

describe("PinSettings change", () => {
  it("should set a PIN without a current one when the profile has none", async () => {
    // Arrange
    const { calls, user } = await pinShown();
    await user.type(field("Nouveau code PIN"), "4826");
    await user.type(field("Confirme le nouveau code PIN"), "4826");

    // Act
    await user.click(screen.getByRole("button", { name: "Poser le code PIN" }));

    // Assert
    await screen.findByRole("button", { name: "Changer le code PIN" });
    expect(argsOf(calls, IPC_COMMANDS.setPin)).toEqual([{ currentPin: null, newPin: "4826" }]);
    expect(notice()).toBe("Code PIN enregistré.");
  });

  it("should ask for the PIN in the settings form when a PIN has just been set", async () => {
    // Arrange
    const { user } = await pinShown();
    await user.type(field("Nouveau code PIN"), "4826");
    await user.type(field("Confirme le nouveau code PIN"), "4826");

    // Act
    await user.click(screen.getByRole("button", { name: "Poser le code PIN" }));

    // Assert
    expect(await screen.findByLabelText("Ton code PIN, pour enregistrer")).toBeTruthy();
  });

  it("should refuse a new PIN and focus it when its format is wrong", async () => {
    // Arrange
    const { calls, user } = await pinShown();
    await user.type(field("Nouveau code PIN"), "12");
    await user.type(field("Confirme le nouveau code PIN"), "12");

    // Act
    await user.click(screen.getByRole("button", { name: "Poser le code PIN" }));

    // Assert
    expect(document.activeElement).toBe(field("Nouveau code PIN"));
    expect(screen.getByText("Le code PIN compte de 4 à 8 chiffres.")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.setPin)).toHaveLength(0);
  });

  it("should refuse a new PIN when the confirmation differs", async () => {
    // Arrange
    const { calls, user } = await pinShown();
    await user.type(field("Nouveau code PIN"), "4826");
    await user.type(field("Confirme le nouveau code PIN"), "4827");

    // Act
    await user.click(screen.getByRole("button", { name: "Poser le code PIN" }));

    // Assert
    expect(document.activeElement).toBe(field("Confirme le nouveau code PIN"));
    expect(screen.getByText("Les deux codes PIN ne sont pas identiques.")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.setPin)).toHaveLength(0);
  });

  it("should ask for the current PIN when the profile has one", async () => {
    // Arrange
    const { calls, user } = await pinShown(WITH_PIN);
    await user.type(field("Nouveau code PIN"), "4826");
    await user.type(field("Confirme le nouveau code PIN"), "4826");

    // Act
    await user.click(screen.getByRole("button", { name: "Changer le code PIN" }));

    // Assert
    expect(document.activeElement).toBe(field("Code PIN actuel"));
    expect(screen.getByText("Saisis ton code PIN actuel.")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.setPin)).toHaveLength(0);
  });

  it("should send the current PIN and empty every field when the PIN changes", async () => {
    // Arrange
    const { calls, user } = await pinShown(WITH_PIN);
    await user.type(field("Code PIN actuel"), "1357");
    await user.type(field("Nouveau code PIN"), "4826");
    await user.type(field("Confirme le nouveau code PIN"), "4826");

    // Act
    await user.click(screen.getByRole("button", { name: "Changer le code PIN" }));

    // Assert
    await screen.findByText("Code PIN enregistré.");
    expect(argsOf(calls, IPC_COMMANDS.setPin)).toEqual([{ currentPin: "1357", newPin: "4826" }]);
    expect(
      ["Code PIN actuel", "Nouveau code PIN", "Confirme le nouveau code PIN"].map(
        (label) => field(label).value,
      ),
    ).toEqual(["", "", ""]);
  });

  it("should focus the emptied current PIN when the core rejects it", async () => {
    // Arrange
    const { user } = await pinShown({
      ...WITH_PIN,
      [IPC_COMMANDS.setPin]: reject({ code: "PIN_REJECTED" }),
    });
    await user.type(field("Code PIN actuel"), "0000");
    await user.type(field("Nouveau code PIN"), "4826");
    await user.type(field("Confirme le nouveau code PIN"), "4826");

    // Act
    await user.click(screen.getByRole("button", { name: "Changer le code PIN" }));

    // Assert
    await screen.findByText("Code PIN incorrect.");
    expect(document.activeElement).toBe(field("Code PIN actuel"));
    expect(notice()).toBe("");
  });

  it("should keep the focus in the field being typed when a refusal is shown", async () => {
    // Arrange
    const { user } = await pinShown({
      ...WITH_PIN,
      [IPC_COMMANDS.setPin]: reject({ code: "PIN_REJECTED" }),
    });
    await user.type(field("Code PIN actuel"), "0000");
    await user.type(field("Nouveau code PIN"), "4826");
    await user.type(field("Confirme le nouveau code PIN"), "4826");
    await user.click(screen.getByRole("button", { name: "Changer le code PIN" }));
    await screen.findByText("Code PIN incorrect.");

    // Act
    await user.click(field("Nouveau code PIN"));
    await user.keyboard("13");

    // Assert
    expect(document.activeElement).toBe(field("Nouveau code PIN"));
    expect(field("Nouveau code PIN").value).toBe("13");
  });

  it("should show the core's message when it refuses for another reason", async () => {
    // Arrange
    const { user } = await pinShown({ [IPC_COMMANDS.setPin]: reject({ code: "STORAGE" }) });
    await user.type(field("Nouveau code PIN"), "4826");
    await user.type(field("Confirme le nouveau code PIN"), "4826");

    // Act
    await user.click(screen.getByRole("button", { name: "Poser le code PIN" }));

    // Assert
    const refusal = await screen.findByText("Erreur d'enregistrement des données.");
    expect(document.activeElement).toBe(refusal);
  });

  it("should clear the previous notice when another PIN form is sent", async () => {
    // Arrange
    const { user } = await pinShown({
      ...WITH_PIN,
      [IPC_COMMANDS.setPin]: () => new Promise(() => undefined),
    });
    await user.type(field("Ton code PIN, pour le retirer"), "1357");
    await user.click(screen.getByRole("button", { name: "Retirer mon code PIN" }));
    await screen.findByText("Code PIN retiré.");
    await user.type(field("Nouveau code PIN"), "4826");
    await user.type(field("Confirme le nouveau code PIN"), "4826");

    // Act
    await user.click(screen.getByRole("button", { name: "Poser le code PIN" }));

    // Assert
    expect(notice()).toBe("");
  });
});

describe("PinSettings removal", () => {
  it("should not offer to remove a PIN when the profile has none", async () => {
    // Act
    await pinShown();

    // Assert
    expect(screen.queryByRole("button", { name: "Retirer mon code PIN" })).toBeNull();
  });

  it("should require the PIN before removing it", async () => {
    // Arrange
    const { calls, user } = await pinShown(WITH_PIN);

    // Act
    await user.click(screen.getByRole("button", { name: "Retirer mon code PIN" }));

    // Assert
    expect(document.activeElement).toBe(field("Ton code PIN, pour le retirer"));
    expect(argsOf(calls, IPC_COMMANDS.clearPin)).toHaveLength(0);
  });

  it("should remove the PIN and move the focus to the section title when confirmed", async () => {
    // Arrange
    const { calls, user } = await pinShown(WITH_PIN);
    await user.type(field("Ton code PIN, pour le retirer"), "1357");

    // Act
    await user.click(screen.getByRole("button", { name: "Retirer mon code PIN" }));

    // Assert
    await screen.findByRole("button", { name: "Poser le code PIN" });
    expect(argsOf(calls, IPC_COMMANDS.clearPin)).toEqual([{ currentPin: "1357" }]);
    expect(notice()).toBe("Code PIN retiré.");
    expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Code PIN" }));
  });
});

describe("PinSettings reset", () => {
  it("should ask to tick a confirmation before a reset when the profile has no PIN", async () => {
    // Arrange
    const { calls, user } = await pinShown();

    // Act
    await user.click(screen.getByRole("button", { name: "Retirer le code PIN de Maman" }));

    // Assert
    expect(document.activeElement).toBe(
      screen.getByRole("checkbox", { name: "Je veux retirer le code PIN de Maman" }),
    );
    expect(screen.getByText("Coche la case pour confirmer.")).toBeTruthy();
    expect(argsOf(calls, IPC_COMMANDS.resetPin)).toHaveLength(0);
  });

  it("should reset another profile's PIN without a PIN when confirmed and the profile has none", async () => {
    // Arrange
    const { calls, user } = await pinShown();
    await user.click(
      screen.getByRole("checkbox", { name: "Je veux retirer le code PIN de Maman" }),
    );

    // Act
    await user.click(screen.getByRole("button", { name: "Retirer le code PIN de Maman" }));

    // Assert
    await screen.findByText("Aucun autre profil n'a de code PIN.");
    expect(argsOf(calls, IPC_COMMANDS.resetPin)).toEqual([{ targetId: "maman", pin: null }]);
    expect(notice()).toBe("Code PIN de Maman retiré.");
  });

  it("should ask for the own PIN before a reset when the profile has one", async () => {
    // Arrange
    const { calls, user } = await pinShown(WITH_PIN);

    // Act
    await user.click(screen.getByRole("button", { name: "Retirer le code PIN de Maman" }));

    // Assert
    expect(document.activeElement).toBe(field("Ton code PIN, pour confirmer"));
    expect(argsOf(calls, IPC_COMMANDS.resetPin)).toHaveLength(0);
  });

  it("should send the own PIN with the chosen profile when resetting", async () => {
    // Arrange
    const { calls, user } = await pinShown({
      ...WITH_PIN,
      [IPC_COMMANDS.listProfiles]: answer([
        MELVYN,
        MAMAN,
        { id: "lea", displayName: "Léa", hasPin: true },
      ]),
    });
    await user.click(screen.getByRole("radio", { name: "Léa" }));
    await user.type(field("Ton code PIN, pour confirmer"), "1357");

    // Act
    await user.click(screen.getByRole("button", { name: "Retirer le code PIN de Léa" }));

    // Assert
    await screen.findByText("Code PIN de Léa retiré.");
    expect(argsOf(calls, IPC_COMMANDS.resetPin)).toEqual([{ targetId: "lea", pin: "1357" }]);
    expect(screen.getByRole("radio", { name: "Maman" })).toHaveProperty("checked", true);
  });

  it("should say no other profile has a PIN when none does", async () => {
    // Act
    await pinShown({
      [IPC_COMMANDS.listProfiles]: answer([MELVYN, { ...MAMAN, hasPin: false }]),
    });

    // Assert
    expect(screen.getByText("Aucun autre profil n'a de code PIN.")).toBeTruthy();
    expect(screen.queryByRole("radio", { name: "Maman" })).toBeNull();
  });
});

describe("PinSettings exclusivity", () => {
  it("should hold the other PIN forms while one is sending", async () => {
    // Arrange
    const { calls, user } = await pinShown({
      ...WITH_PIN,
      [IPC_COMMANDS.setPin]: () => new Promise(() => undefined),
    });
    await user.type(field("Code PIN actuel"), "1357");
    await user.type(field("Nouveau code PIN"), "4826");
    await user.type(field("Confirme le nouveau code PIN"), "4826");
    await user.click(screen.getByRole("button", { name: "Changer le code PIN" }));
    await user.type(field("Ton code PIN, pour le retirer"), "1357");

    // Act
    await user.click(screen.getByRole("button", { name: "Retirer mon code PIN" }));

    // Assert
    expect(argsOf(calls, IPC_COMMANDS.clearPin)).toHaveLength(0);
    expect(
      screen.getByRole("button", { name: "Retirer mon code PIN" }).getAttribute("aria-disabled"),
    ).toBe("true");
  });

  it("should not ask for a removed PIN when another form was refused before", async () => {
    // Arrange
    const { user } = await pinShown({
      ...WITH_PIN,
      [IPC_COMMANDS.setPin]: reject({ code: "PIN_REJECTED" }),
    });
    await user.type(field("Code PIN actuel"), "0000");
    await user.type(field("Nouveau code PIN"), "4826");
    await user.type(field("Confirme le nouveau code PIN"), "4826");
    await user.click(screen.getByRole("button", { name: "Changer le code PIN" }));
    await screen.findByText("Code PIN incorrect.");
    await user.type(field("Ton code PIN, pour le retirer"), "1357");

    // Act
    await user.click(screen.getByRole("button", { name: "Retirer mon code PIN" }));

    // Assert
    await screen.findByText("Code PIN retiré.");
    expect(screen.queryByLabelText("Code PIN actuel")).toBeNull();
  });
});
