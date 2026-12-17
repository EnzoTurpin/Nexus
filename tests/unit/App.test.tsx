import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { App } from "../../src/App";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";

afterEach(() => {
  cleanup();
  clearMocks();
});

describe("App", () => {
  it("should display the application version when the backend answers", async () => {
    // Arrange
    mockIPC((command) => (command === IPC_COMMANDS.appVersion ? "0.1.0" : null));

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText("Version 0.1.0")).toBeTruthy();
  });

  it("should display a fallback message when the backend fails", async () => {
    // Arrange
    mockIPC(() => {
      throw new Error("IPC indisponible");
    });

    // Act
    render(<App />);

    // Assert
    expect(await screen.findByText("Version indisponible")).toBeTruthy();
  });

  it("should display a loading message when the backend has not answered yet", () => {
    // Arrange
    mockIPC(() => new Promise<never>(() => undefined));

    // Act
    render(<App />);

    // Assert
    expect(screen.getByText("Lecture de la version…")).toBeTruthy();
  });

  it("should expose the product name as the main heading when rendered", () => {
    // Arrange
    mockIPC(() => new Promise<never>(() => undefined));

    // Act
    render(<App />);

    // Assert
    expect(screen.getByRole("heading", { level: 1, name: "NEXUS" })).toBeTruthy();
  });
});
