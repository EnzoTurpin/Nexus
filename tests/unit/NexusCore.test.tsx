import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { NexusCore } from "../../src/components/core/NexusCore";

afterEach(cleanup);

describe("NexusCore", () => {
  it("should stay out of the accessibility tree when rendered", () => {
    // Act
    const { container } = render(<NexusCore state="idle" label="NEXUS" />);

    // Assert
    expect(container.querySelector("svg")?.getAttribute("aria-hidden")).toBe("true");
  });

  it.each([
    "idle",
    "listening",
    "thinking",
    "replying",
    "speaking",
    "confirming",
    "stopped",
  ] as const)("should carry its state as a class when it is %s", (state) => {
    // Act
    const { container } = render(<NexusCore state={state} />);

    // Assert
    expect(container.querySelector(`svg.core--${state}`)).not.toBeNull();
  });

  it.each(["listening", "replying", "speaking"] as const)(
    "should draw the wave when words go through and it is %s",
    (state) => {
      // Act
      const { container } = render(<NexusCore state={state} />);

      // Assert
      expect(container.querySelector(".core__wave")).not.toBeNull();
    },
  );

  it("should draw no lit gauge when no fraction is given", () => {
    // Act
    const { container } = render(<NexusCore state="idle" />);

    // Assert
    expect(container.querySelector(".core__gauge")).toBeNull();
  });

  it("should draw the lit gauge when a fraction is given", () => {
    // Act
    const { container } = render(<NexusCore state="confirming" gauge={0.7} />);

    // Assert
    expect(container.querySelector(".core__gauge")).not.toBeNull();
  });

  it("should give each core its own gradient when two are rendered", () => {
    // Act
    const { container } = render(
      <>
        <NexusCore state="idle" />
        <NexusCore state="idle" />
      </>,
    );

    // Assert
    const ids = Array.from(container.querySelectorAll("radialGradient"), (node) => node.id);
    expect(new Set(ids).size).toBe(2);
  });
});
