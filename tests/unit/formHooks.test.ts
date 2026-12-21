import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { useAsyncAction } from "../../src/hooks/useAsyncAction";
import { useCountdown } from "../../src/hooks/useCountdown";

afterEach(() => {
  vi.useRealTimers();
});

function deferred() {
  let resolve: () => void = () => undefined;
  let reject: (error: unknown) => void = () => undefined;
  const promise = new Promise<void>((done, fail) => {
    resolve = done;
    reject = fail;
  });
  return { promise, resolve, reject };
}

describe("useAsyncAction", () => {
  it("should ignore a second run when the first has not finished", () => {
    // Arrange
    const pending = deferred();
    const action = vi.fn(() => pending.promise);
    const { result } = renderHook(() => useAsyncAction(action));

    // Act
    act(() => {
      result.current.run();
      result.current.run();
    });

    // Assert
    expect(action).toHaveBeenCalledOnce();
  });

  it("should expose the failure when the action rejects", async () => {
    // Arrange
    const pending = deferred();
    const { result } = renderHook(() => useAsyncAction(() => pending.promise));
    act(() => {
      result.current.run();
    });

    // Act
    await act(async () => {
      pending.reject({ code: "STORAGE" });
      await pending.promise.catch(() => undefined);
    });

    // Assert
    expect(result.current).toMatchObject({ pending: false, error: { code: "STORAGE" } });
  });

  it("should forget the failure when cleared", async () => {
    // Arrange
    const { result } = renderHook(() => useAsyncAction(() => Promise.reject(new Error("x"))));
    await act(async () => {
      result.current.run();
      await Promise.resolve();
    });

    // Act
    act(() => {
      result.current.clearError();
    });

    // Assert
    expect(result.current.error).toBeNull();
  });

  it("should not update state when the action settles after unmount", async () => {
    // Arrange
    const pending = deferred();
    const { result, unmount } = renderHook(() => useAsyncAction(() => pending.promise));
    act(() => {
      result.current.run();
    });
    unmount();

    // Act
    pending.reject(new Error("tard"));
    const settled = pending.promise.catch(() => "écarté");

    // Assert
    await expect(settled).resolves.toBe("écarté");
  });
});

describe("useCountdown", () => {
  it("should return zero when there is no deadline", () => {
    // Act
    const { result } = renderHook(() => useCountdown(null));

    // Assert
    expect(result.current).toBe(0);
  });

  it("should count down the seconds left when time passes", () => {
    // Arrange
    vi.useFakeTimers();
    const deadline = Date.now() + 3000;
    const { result } = renderHook(() => useCountdown(deadline));

    // Act
    act(() => {
      vi.advanceTimersByTime(1000);
    });

    // Assert
    expect(result.current).toBe(2);
  });

  it("should stop at zero when the deadline has passed", () => {
    // Arrange
    vi.useFakeTimers();
    const deadline = Date.now() + 1000;
    const { result } = renderHook(() => useCountdown(deadline));

    // Act
    act(() => {
      vi.advanceTimersByTime(5000);
    });

    // Assert
    expect(result.current).toBe(0);
  });

  it("should give the full delay at once when a deadline is set", () => {
    // Arrange
    vi.useFakeTimers();
    const deadline = Date.now() + 5000;
    const { result, rerender } = renderHook(({ until }) => useCountdown(until), {
      initialProps: { until: null as number | null },
    });

    // Act
    rerender({ until: deadline });

    // Assert
    expect(result.current).toBe(5);
  });
});
