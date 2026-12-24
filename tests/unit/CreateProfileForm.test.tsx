import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { draftErrors } from "../../src/features/profiles/createProfileDraft";
import { MAMAN, MELVYN } from "./support/fixtures";
import { appBackend } from "./support/appBackend";
import { answer, contractRejection, mockBackend, reject } from "./support/mockBackend";

afterEach(() => {
  cleanup();
  clearMocks();
});

const HELENE = { id: "helene", displayName: "Hélène", hasPin: true };

function backendCreating(overrides = {}) {
  let created = false;
  return mockBackend(
    appBackend({
      [IPC_COMMANDS.listProfiles]: () => (created ? [MELVYN, MAMAN, HELENE] : [MELVYN, MAMAN]),
      [IPC_COMMANDS.createProfile]: () => {
        created = true;
        return HELENE;
      },
      [IPC_COMMANDS.unlockProfile]: answer({ ...HELENE, pinResets: [] }),
      ...overrides,
    }),
  );
}

async function openForm() {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Créer un profil" }));
  return user;
}

describe("draftErrors", () => {
  it.each([
    ["an empty name", { name: "  ", pin: "", confirmation: "" }, "name"],
    ["a name over 40 characters", { name: "x".repeat(41), pin: "", confirmation: "" }, "name"],
    ["a short PIN", { name: "Léo", pin: "12", confirmation: "12" }, "pin"],
    ["different PINs", { name: "Léo", pin: "4826", confirmation: "4827" }, "confirmation"],
  ])("should flag %s", (_case, draft, field) => {
    // Act
    const errors = draftErrors(draft);

    // Assert
    expect(errors[field as keyof typeof errors]).not.toBeNull();
  });

  it("should accept a draft without PIN when the name is valid", () => {
    // Act
    const errors = draftErrors({ name: "Léo", pin: "", confirmation: "" });

    // Assert
    expect(errors).toEqual({ name: null, pin: null, confirmation: null });
  });
});

describe("CreateProfileForm", () => {
  it("should advise against reusing a bank or phone code when choosing a PIN", async () => {
    // Arrange
    backendCreating();

    // Act
    await openForm();

    // Assert
    expect(screen.getByText(/Évite le code de ta carte bancaire/)).toBeTruthy();
  });

  it("should show the field errors without calling the backend when the draft is invalid", async () => {
    // Arrange
    const calls = backendCreating();
    const user = await openForm();
    await user.type(screen.getByLabelText("Code PIN (facultatif)"), "12");

    // Act
    await user.click(screen.getByRole("button", { name: "Créer le profil" }));

    // Assert
    expect(screen.getAllByRole("alert")).toHaveLength(3);
    expect(calls.some((call) => call.command === IPC_COMMANDS.createProfile)).toBe(false);
  });

  it("should create the profile with a derived identifier then open it", async () => {
    // Arrange
    const calls = backendCreating();
    const user = await openForm();
    await user.type(screen.getByLabelText("Prénom ou nom affiché"), " Hélène ");
    await user.type(screen.getByLabelText("Code PIN (facultatif)"), "4826");
    await user.type(screen.getByLabelText("Confirme le code PIN"), "4826");

    // Act
    await user.click(screen.getByRole("button", { name: "Créer le profil" }));

    // Assert
    expect(await screen.findByRole("heading", { name: "Bonjour Hélène" })).toBeTruthy();
    expect(calls.find((call) => call.command === IPC_COMMANDS.createProfile)?.args).toEqual({
      id: "helene",
      displayName: "Hélène",
      pin: "4826",
    });
    expect(calls.find((call) => call.command === IPC_COMMANDS.unlockProfile)?.args).toEqual({
      id: "helene",
      pin: "4826",
    });
  });

  it("should show the backend error when the creation fails", async () => {
    // Arrange
    backendCreating({ [IPC_COMMANDS.createProfile]: reject({ code: "PROFILE_ALREADY_EXISTS" }) });
    const user = await openForm();
    await user.type(screen.getByLabelText("Prénom ou nom affiché"), "Maman");

    // Act
    await user.click(screen.getByRole("button", { name: "Créer le profil" }));

    // Assert
    expect(await screen.findByText("Ce profil existe déjà.")).toBeTruthy();
  });

  it("should ask for another name when one looking alike is taken", async () => {
    // Arrange
    backendCreating({ [IPC_COMMANDS.createProfile]: reject({ code: "DISPLAY_NAME_TAKEN" }) });
    const user = await openForm();
    await user.type(screen.getByLabelText("Prénom ou nom affiché"), "maman");

    // Act
    await user.click(screen.getByRole("button", { name: "Créer le profil" }));

    // Assert
    expect(await screen.findByText(/Un autre profil porte déjà ce nom/)).toBeTruthy();
  });

  it("should open the created profile without creating another when retried after a failed unlock", async () => {
    // Arrange
    let unlocks = 0;
    const calls = backendCreating({
      [IPC_COMMANDS.createProfile]: answer({ ...HELENE, hasPin: false }),
      [IPC_COMMANDS.unlockProfile]: () =>
        unlocks++ === 0
          ? contractRejection({ code: "KEYRING_UNAVAILABLE" })
          : { ...HELENE, pinResets: [] },
    });
    const user = await openForm();
    await user.type(screen.getByLabelText("Prénom ou nom affiché"), "Hélène");
    await user.click(screen.getByRole("button", { name: "Créer le profil" }));
    await screen.findByText("Le Gestionnaire d'identifiants Windows ne répond pas.");

    // Act
    await user.click(screen.getByRole("button", { name: "Créer le profil" }));

    // Assert
    expect(await screen.findByRole("heading", { name: "Bonjour Hélène" })).toBeTruthy();
    expect(calls.filter((call) => call.command === IPC_COMMANDS.createProfile)).toHaveLength(1);
  });

  it("should move the focus to the first invalid field when the draft is refused", async () => {
    // Arrange
    backendCreating();
    const user = await openForm();

    // Act
    await user.click(screen.getByRole("button", { name: "Créer le profil" }));

    // Assert
    expect(document.activeElement).toBe(screen.getByLabelText("Prénom ou nom affiché"));
  });

  it("should return to the profiles when the creation is cancelled", async () => {
    // Arrange
    backendCreating();
    const user = await openForm();

    // Act
    await user.click(screen.getByRole("button", { name: "Annuler" }));

    // Assert
    expect(screen.getByRole("heading", { name: "Qui utilise NEXUS ?" })).toBeTruthy();
  });

  it("should offer no cancel button when creating the first profile", async () => {
    // Arrange
    mockBackend(appBackend({ [IPC_COMMANDS.listProfiles]: answer([]) }));

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByRole("heading", { name: "Crée ton profil" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Annuler" })).toBeNull();
  });

  it("should open the general settings when no profile exists yet", async () => {
    // Arrange
    mockBackend(appBackend({ [IPC_COMMANDS.listProfiles]: answer([]) }));
    render(<App />);
    const user = userEvent.setup();

    // Act
    await user.click(await screen.findByRole("button", { name: "Paramètres" }));

    // Assert
    expect(await screen.findByRole("heading", { name: "Paramètres" })).toBeTruthy();
  });

  it("should ask for the PIN again when the created profile could not be opened", async () => {
    // Arrange
    const calls = backendCreating({
      [IPC_COMMANDS.unlockProfile]: reject({ code: "KEYRING_UNAVAILABLE" }),
    });
    const user = await openForm();
    await user.type(screen.getByLabelText("Prénom ou nom affiché"), "Hélène");
    await user.type(screen.getByLabelText("Code PIN (facultatif)"), "4826");
    await user.type(screen.getByLabelText("Confirme le code PIN"), "4826");
    await user.click(screen.getByRole("button", { name: "Créer le profil" }));
    await screen.findByText("Le Gestionnaire d'identifiants Windows ne répond pas.");

    // Act
    await user.click(screen.getByRole("button", { name: "Créer le profil" }));

    // Assert
    expect(document.activeElement).toBe(screen.getByLabelText("Code PIN (facultatif)"));
    expect(calls.filter((call) => call.command === IPC_COMMANDS.unlockProfile)).toHaveLength(1);
  });

  it("should not cancel when the creation is under way", async () => {
    // Arrange
    backendCreating({ [IPC_COMMANDS.createProfile]: () => new Promise(() => undefined) });
    const user = await openForm();
    await user.type(screen.getByLabelText("Prénom ou nom affiché"), "Hélène");

    // Act
    await user.click(screen.getByRole("button", { name: "Créer le profil" }));

    // Assert
    expect(screen.getByRole("button", { name: "Annuler" })).toHaveProperty("disabled", true);
  });
});
