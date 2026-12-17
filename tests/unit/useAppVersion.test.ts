import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { useAppVersion } from "../../src/hooks/useAppVersion";

afterEach(() => {
  clearMocks();
});

describe("useAppVersion", () => {
  it("should switch to the ready state when the backend answers", async () => {
    // Arrange
    mockIPC(() => "0.1.0");

    // Act
    const { result } = renderHook(() => useAppVersion());

    // Assert
    await waitFor(() => {
      expect(result.current).toEqual({ status: "ready", value: "0.1.0" });
    });
  });

  it("should keep the loading state when unmounted before the answer", async () => {
    // Arrange
    let answer: (value: string) => void = () => undefined;
    mockIPC(
      () =>
        new Promise<string>((resolve) => {
          answer = resolve;
        }),
    );
    const { result, unmount } = renderHook(() => useAppVersion());

    // Act
    unmount();
    answer("0.1.0");
    await new Promise((resolve) => setTimeout(resolve, 0));

    // Assert
    expect(result.current).toEqual({ status: "loading" });
  });
});
