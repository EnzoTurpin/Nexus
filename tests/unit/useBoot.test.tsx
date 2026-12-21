import { clearMocks } from "@tauri-apps/api/mocks";
import { renderHook, waitFor } from "@testing-library/react";
import { StrictMode, type ReactNode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { AppAction } from "../../src/app/appReducer";
import { useBoot } from "../../src/app/useBoot";
import { IPC_COMMANDS } from "../../src/constants/IPC_COMMANDS";
import { MELVYN } from "./support/fixtures";
import { answer, mockBackend } from "./support/mockBackend";

afterEach(() => {
  clearMocks();
});

function strict({ children }: { children: ReactNode }) {
  return <StrictMode>{children}</StrictMode>;
}

describe("useBoot", () => {
  it("should dispatch a single boot result when effects run twice in StrictMode", async () => {
    // Arrange
    mockBackend({
      [IPC_COMMANDS.apiKeyStatus]: answer({ configured: true }),
      [IPC_COMMANDS.activeProfile]: answer(null),
      [IPC_COMMANDS.listProfiles]: answer([MELVYN]),
      [IPC_COMMANDS.emergencyShortcutStatus]: answer({ registered: true, shortcut: "x" }),
    });
    const actions: AppAction[] = [];
    const dispatch = vi.fn((action: AppAction) => actions.push(action));

    // Act
    renderHook(() => useBoot(dispatch), { wrapper: strict });

    // Assert
    await waitFor(() => {
      expect(actions.filter((action) => action.type === "booted")).toHaveLength(1);
    });
  });
});
