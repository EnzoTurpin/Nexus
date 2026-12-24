import { describe, expect, it } from "vitest";

import {
  type AppState,
  INITIAL_APP_STATE,
  appReducer,
  firstScreen,
} from "../../src/app/appReducer";
import { ACTIVE_MELVYN, MAMAN, snapshot } from "./support/fixtures";

const UNLOCKED: AppState = {
  ...INITIAL_APP_STATE,
  activeProfile: ACTIVE_MELVYN,
  screen: { name: "main", view: "chat" },
};

describe("firstScreen", () => {
  it.each([
    ["the chat", snapshot({ activeProfile: ACTIVE_MELVYN }), { name: "main", view: "chat" }],
    [
      "the API key form",
      snapshot({ apiKey: { configured: false }, profiles: [] }),
      { name: "apiKeySetup" },
    ],
    ["the profiles without key", snapshot({ apiKey: { configured: false } }), { name: "profiles" }],
    ["the profiles without profile", snapshot({ profiles: [] }), { name: "profiles" }],
  ])("should open %s when the snapshot calls for it", (_case, boot, expected) => {
    // Act
    const screen = firstScreen(boot);

    // Assert
    expect(screen).toEqual(expected);
  });
});

describe("appReducer", () => {
  it("should copy the snapshot when booted", () => {
    // Arrange
    const boot = snapshot({ shortcut: { registered: false, shortcut: "control+alt+Escape" } });

    // Act
    const state = appReducer(INITIAL_APP_STATE, { type: "booted", snapshot: boot });

    // Assert
    expect(state).toMatchObject({
      apiKeyConfigured: true,
      shortcutRegistered: false,
      profiles: boot.profiles,
    });
  });

  it("should show the failure when booting fails", () => {
    // Arrange
    const error = { code: "STORAGE" };

    // Act
    const state = appReducer(INITIAL_APP_STATE, { type: "bootFailed", error });

    // Assert
    expect(state.screen).toEqual({ name: "bootFailed", error });
  });

  it("should go back to the boot screen when booting starts again", () => {
    // Arrange
    const failed = appReducer(INITIAL_APP_STATE, { type: "bootFailed", error: null });

    // Act
    const state = appReducer(failed, { type: "bootStarted" });

    // Assert
    expect(state.screen).toEqual({ name: "boot" });
  });

  it("should mark the key configured and show the profiles when the key is saved", () => {
    // Arrange
    const waiting: AppState = { ...INITIAL_APP_STATE, screen: { name: "apiKeySetup" } };

    // Act
    const state = appReducer(waiting, { type: "apiKeySaved" });

    // Assert
    expect(state).toMatchObject({ apiKeyConfigured: true, screen: { name: "profiles" } });
  });

  it("should keep the current screen when the key is saved after leaving its form", () => {
    // Act
    const state = appReducer(UNLOCKED, { type: "apiKeySaved" });

    // Assert
    expect(state).toMatchObject({ apiKeyConfigured: true, screen: UNLOCKED.screen });
  });

  it("should add a created profile once when it is reported twice", () => {
    // Arrange
    const once = appReducer(INITIAL_APP_STATE, { type: "profileCreated", profile: MAMAN });

    // Act
    const state = appReducer(once, { type: "profileCreated", profile: MAMAN });

    // Assert
    expect(state.profiles).toEqual([MAMAN]);
  });

  it("should show the profiles without a key when the key is skipped", () => {
    // Act
    const state = appReducer(INITIAL_APP_STATE, { type: "apiKeySkipped" });

    // Assert
    expect(state).toMatchObject({ apiKeyConfigured: false, screen: { name: "profiles" } });
  });

  it("should replace the profiles when they are loaded", () => {
    // Act
    const state = appReducer(INITIAL_APP_STATE, { type: "profilesLoaded", profiles: [MAMAN] });

    // Assert
    expect(state.profiles).toEqual([MAMAN]);
  });

  it("should open the chat when a profile is unlocked", () => {
    // Act
    const state = appReducer(INITIAL_APP_STATE, {
      type: "profileUnlocked",
      profile: ACTIVE_MELVYN,
    });

    // Assert
    expect(state).toMatchObject({
      activeProfile: ACTIVE_MELVYN,
      screen: { name: "main", view: "chat" },
    });
  });

  it("should forget the profile and show the profiles when locked", () => {
    // Act
    const state = appReducer(UNLOCKED, { type: "profileLocked" });

    // Assert
    expect(state).toMatchObject({ activeProfile: null, screen: { name: "profiles" } });
  });

  it("should switch view when a profile is active", () => {
    // Act
    const state = appReducer(UNLOCKED, { type: "viewChanged", view: "settings" });

    // Assert
    expect(state.screen).toEqual({ name: "main", view: "settings" });
  });

  it("should set the settings aside when the conversation is needed", () => {
    // Arrange
    const settings = appReducer(UNLOCKED, { type: "viewChanged", view: "settings" });

    // Act
    const state = appReducer(settings, { type: "conversationNeeded" });

    // Assert
    expect(state.screen).toEqual({ name: "main", view: "chat", settingsSetAside: true });
  });

  it("should change nothing when the needed conversation is already shown", () => {
    // Act
    const state = appReducer(UNLOCKED, { type: "conversationNeeded" });

    // Assert
    expect(state).toBe(UNLOCKED);
  });

  it("should ignore a view change when no profile is active", () => {
    // Act
    const state = appReducer(INITIAL_APP_STATE, { type: "viewChanged", view: "settings" });

    // Assert
    expect(state).toBe(INITIAL_APP_STATE);
  });

  it("should store the shortcut registration when checked", () => {
    // Act
    const state = appReducer(INITIAL_APP_STATE, { type: "shortcutChecked", registered: false });

    // Assert
    expect(state.shortcutRegistered).toBe(false);
  });

  it("should open the general settings when the profiles are shown", () => {
    // Arrange
    const choosing: AppState = { ...INITIAL_APP_STATE, screen: { name: "profiles" } };

    // Act
    const state = appReducer(choosing, { type: "generalSettingsOpened" });

    // Assert
    expect(state.screen).toEqual({ name: "generalSettings" });
  });

  it("should ignore the general settings when a profile is open", () => {
    // Act
    const state = appReducer(UNLOCKED, { type: "generalSettingsOpened" });

    // Assert
    expect(state).toBe(UNLOCKED);
  });

  it("should show the profiles when the general settings are closed", () => {
    // Arrange
    const open: AppState = { ...INITIAL_APP_STATE, screen: { name: "generalSettings" } };

    // Act
    const state = appReducer(open, { type: "generalSettingsClosed" });

    // Assert
    expect(state.screen).toEqual({ name: "profiles" });
  });

  it("should ignore a settings closing when the settings are not shown", () => {
    // Act
    const state = appReducer(UNLOCKED, { type: "generalSettingsClosed" });

    // Assert
    expect(state).toBe(UNLOCKED);
  });

  it("should stay in the general settings when the key is saved there", () => {
    // Arrange
    const open: AppState = { ...INITIAL_APP_STATE, screen: { name: "generalSettings" } };

    // Act
    const state = appReducer(open, { type: "apiKeySaved" });

    // Assert
    expect(state.screen).toEqual({ name: "generalSettings" });
    expect(state.apiKeyConfigured).toBe(true);
  });

  it("should mark the key missing when it is deleted", () => {
    // Arrange
    const configured: AppState = { ...INITIAL_APP_STATE, apiKeyConfigured: true };

    // Act
    const state = appReducer(configured, { type: "apiKeyDeleted" });

    // Assert
    expect(state.apiKeyConfigured).toBe(false);
  });

  it("should rename the active profile and its card when it is renamed", () => {
    // Arrange
    const open: AppState = { ...UNLOCKED, profiles: [ACTIVE_MELVYN, MAMAN] };

    // Act
    const state = appReducer(open, { type: "activeProfileRenamed", displayName: "Mel" });

    // Assert
    expect([state.activeProfile?.displayName, state.profiles.map((p) => p.displayName)]).toEqual([
      "Mel",
      ["Mel", "Maman"],
    ]);
  });

  it("should mark the active profile and its card as protected when it sets a PIN", () => {
    // Arrange
    const open: AppState = { ...UNLOCKED, profiles: [ACTIVE_MELVYN, MAMAN] };

    // Act
    const state = appReducer(open, { type: "activePinChanged", hasPin: true });

    // Assert
    expect([state.activeProfile?.hasPin, state.profiles.map((p) => p.hasPin)]).toEqual([
      true,
      [true, true],
    ]);
  });

  it("should ignore a PIN change when no profile is active", () => {
    // Act
    const state = appReducer(INITIAL_APP_STATE, { type: "activePinChanged", hasPin: true });

    // Assert
    expect(state).toBe(INITIAL_APP_STATE);
  });

  it("should mark another profile as unprotected when its PIN is reset", () => {
    // Arrange
    const open: AppState = { ...UNLOCKED, profiles: [ACTIVE_MELVYN, MAMAN] };

    // Act
    const state = appReducer(open, { type: "profilePinReset", id: "maman" });

    // Assert
    expect(state.profiles.map((p) => p.hasPin)).toEqual([false, false]);
  });

  it("should leave the active profile alone when a reset names it", () => {
    // Arrange
    const open: AppState = { ...UNLOCKED, profiles: [{ ...ACTIVE_MELVYN, hasPin: true }, MAMAN] };

    // Act
    const state = appReducer(open, { type: "profilePinReset", id: ACTIVE_MELVYN.id });

    // Assert
    expect(state).toBe(open);
  });

  it("should ignore a rename when no profile is active", () => {
    // Act
    const state = appReducer(INITIAL_APP_STATE, {
      type: "activeProfileRenamed",
      displayName: "Mel",
    });

    // Assert
    expect(state).toBe(INITIAL_APP_STATE);
  });
});
