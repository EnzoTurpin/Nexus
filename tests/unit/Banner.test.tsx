import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { Banner } from "../../src/components/Banner";

afterEach(() => {
  cleanup();
});

describe("Banner", () => {
  it("should state the severity in words when it is a warning", () => {
    // Act
    render(<Banner tone="warning">Raccourci pris.</Banner>);

    // Assert
    expect(screen.getByRole("alert").textContent).toBe("Attention : Raccourci pris.");
  });

  it("should offer no close button when it cannot be dismissed", () => {
    // Act
    render(<Banner tone="info">Arrêt effectué.</Banner>);

    // Assert
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("should call onDismiss when the close button is pressed", () => {
    // Arrange
    const onDismiss = vi.fn();
    render(
      <Banner tone="info" onDismiss={onDismiss}>
        Arrêt effectué.
      </Banner>,
    );

    // Act
    fireEvent.click(screen.getByRole("button", { name: "Fermer" }));

    // Assert
    expect(onDismiss).toHaveBeenCalledOnce();
  });
});
