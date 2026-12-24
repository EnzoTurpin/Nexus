import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { SettingsNav, spentShare } from "../../src/features/profileSettings/SettingsNav";
import { SETTINGS_SECTIONS } from "../../src/features/profileSettings/settingsSections";
import { USAGE } from "./support/fixtures";

beforeEach(() => {
  // jsdom ne sait pas faire défiler.
  Element.prototype.scrollIntoView = vi.fn();
});

afterEach(cleanup);

function linkNames(): (string | null)[] {
  return screen.getAllByRole("link").map((link) => link.textContent);
}

describe("SettingsNav", () => {
  it("should focus the heading when its link is clicked", async () => {
    // Arrange
    render(
      <>
        <SettingsNav usage={USAGE} formShown />
        <h3 id={SETTINGS_SECTIONS.pin} tabIndex={-1}>
          Titre du PIN
        </h3>
      </>,
    );

    // Act
    await userEvent.setup().click(screen.getByRole("link", { name: "Code PIN" }));

    // Assert
    expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Titre du PIN" }));
  });

  it("should leave the address unchanged when a link is clicked", async () => {
    // Arrange
    render(<SettingsNav usage={USAGE} formShown />);

    // Act
    await userEvent.setup().click(screen.getByRole("link", { name: "Dossiers" }));

    // Assert
    expect(window.location.hash).toBe("");
  });

  it("should hide the links of the form when the settings are not loaded", () => {
    // Act
    render(<SettingsNav usage={null} formShown={false} />);

    // Assert
    expect(linkNames()).toEqual([
      "Consommation",
      "Voix",
      "Souvenirs",
      "Routines",
      "Dossiers",
      "Applications",
      "Clavier et souris",
      "Sites interdits",
      "Code PIN",
    ]);
  });

  it("should not announce the empty places when the settings are not loaded", () => {
    // Act
    render(<SettingsNav usage={null} formShown={false} />);

    // Assert
    expect(screen.getAllByRole("listitem")).toHaveLength(9);
  });

  it("should show the spent share when the profile has a budget", () => {
    // Act
    render(<SettingsNav usage={USAGE} formShown />);

    // Assert
    expect(screen.getByText("60 %")).toBeTruthy();
  });

  it("should show no share when the profile has no budget", () => {
    // Act
    const share = spentShare({ ...USAGE, budgetMicros: null });

    // Assert
    expect(share).toBeNull();
  });
});
