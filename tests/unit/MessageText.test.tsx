import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { MessageText } from "../../src/features/conversation/MessageText";

afterEach(cleanup);

describe("MessageText", () => {
  it("should show bold words without their stars when NEXUS writes Markdown", () => {
    // Act
    render(<MessageText text="Il est **23 h 02**, mercredi." />);

    // Assert
    expect(screen.getByText("23 h 02").tagName).toBe("STRONG");
  });

  it("should show each item with its mark when the reply holds a list", () => {
    // Act
    render(<MessageText text={"1. Lait\n   - entier"} />);

    // Assert
    expect(screen.getAllByRole("listitem").map((item) => item.textContent)).toEqual([
      "1.Lait•entier",
      "•entier",
    ]);
  });

  it("should isolate the address when a title holds a direction sign", () => {
    // Act
    render(<MessageText text={"[Banque\u202E](https://a.fr)"} />);

    // Assert
    expect(screen.getByRole("link").getAttribute("dir")).toBe("ltr");
  });

  it("should show HTML as written when a reply holds some", () => {
    // Act
    const { container } = render(<MessageText text={'<img src="x"> *a*'} />);

    // Assert
    expect(container.querySelector("img")).toBeNull();
  });

  it("should not offer links when the reply is still being written", () => {
    // Act
    render(<MessageText text="https://a.fr/deb" hasLinks={false} />);

    // Assert
    expect(screen.queryByRole("link")).toBeNull();
  });
});
