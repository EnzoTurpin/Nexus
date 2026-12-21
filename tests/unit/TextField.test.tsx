import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { PinField } from "../../src/components/PinField";
import { TextField } from "../../src/components/TextField";

afterEach(() => {
  cleanup();
});

describe("TextField", () => {
  it("should describe the field with its hint and its error when both are present", () => {
    // Act
    render(<TextField label="Nom" value="" onChange={() => undefined} hint="Aide" error="Faux" />);

    // Assert
    const input = screen.getByLabelText("Nom");
    const described = (input.getAttribute("aria-describedby") ?? "").split(" ");
    expect(described.map((id) => document.getElementById(id)?.textContent)).toEqual([
      "Aide",
      "Faux",
    ]);
    expect(input.getAttribute("aria-invalid")).toBe("true");
  });

  it("should not mark the field invalid when there is no error", () => {
    // Act
    render(<TextField label="Nom" value="" onChange={() => undefined} />);

    // Assert
    const input = screen.getByLabelText("Nom");
    expect(input.hasAttribute("aria-invalid")).toBe(false);
    expect(input.hasAttribute("aria-describedby")).toBe(false);
  });
});

describe("PinField", () => {
  it("should mask the PIN and refuse autofill when rendered", () => {
    // Act
    render(<PinField label="Code" value="" onChange={() => undefined} />);

    // Assert
    const input = screen.getByLabelText("Code");
    expect(input.getAttribute("type")).toBe("password");
    expect(input.getAttribute("autocomplete")).toBe("off");
    expect(input.getAttribute("maxlength")).toBe("8");
  });
});
