import { emit } from "@tauri-apps/api/event";
import { clearMocks } from "@tauri-apps/api/mocks";
import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { useAppContext } from "../../src/app/AppContext";
import { IPC_EVENTS } from "../../src/constants/IPC_EVENTS";
import { useEmergencyStop } from "../../src/hooks/useEmergencyStop";
import { mockBackend } from "./support/mockBackend";

afterEach(() => {
  clearMocks();
});

describe("useEmergencyStop", () => {
  it("should report listening when the subscription succeeds", async () => {
    // Arrange
    mockBackend({});

    // Act
    const { result } = renderHook(() => useEmergencyStop(() => undefined));

    // Assert
    await waitFor(() => {
      expect(result.current).toBe("listening");
    });
  });

  it("should call the latest handler when the event arrives after a rerender", async () => {
    // Arrange
    mockBackend({});
    const first = vi.fn();
    const second = vi.fn();
    const { result, rerender } = renderHook(({ handler }) => useEmergencyStop(handler), {
      initialProps: { handler: first },
    });
    await waitFor(() => {
      expect(result.current).toBe("listening");
    });
    rerender({ handler: second });

    // Act
    await act(() => emit(IPC_EVENTS.emergencyStop));

    // Assert
    expect(second).toHaveBeenCalledOnce();
    expect(first).not.toHaveBeenCalled();
  });

  it("should stop listening when unmounted", async () => {
    // Arrange
    mockBackend({});
    const handler = vi.fn();
    const { result, unmount } = renderHook(() => useEmergencyStop(handler));
    await waitFor(() => {
      expect(result.current).toBe("listening");
    });

    // Act
    unmount();
    await emit(IPC_EVENTS.emergencyStop);

    // Assert
    expect(handler).not.toHaveBeenCalled();
  });

  it("should unsubscribe when unmounted before the subscription resolves", async () => {
    // Arrange
    mockBackend({});
    const handler = vi.fn();
    const { unmount } = renderHook(() => useEmergencyStop(handler));

    // Act
    unmount();
    await new Promise((resolve) => setTimeout(resolve, 0));
    await emit(IPC_EVENTS.emergencyStop);

    // Assert
    expect(handler).not.toHaveBeenCalled();
  });
});

describe("useAppContext", () => {
  it("should throw when used outside the provider", () => {
    expect(() => renderHook(() => useAppContext())).toThrow("hors de AppProvider");
  });
});
