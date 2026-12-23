import { describe, expect, it } from "vitest";

import {
  arcPath,
  dashes,
  gaugeDashes,
  litCells,
  wavePath,
} from "../../src/components/core/coreGeometry";

describe("coreGeometry", () => {
  it("should convert degrees to lengths on the circle when dashes are computed", () => {
    // Act
    const pattern = dashes(100, [180, 90]);

    // Assert
    expect(pattern).toBe("314.2 157.1");
  });

  it.each([
    ["an empty gauge", 0, 0],
    ["half a gauge", 0.5, 60],
    ["a full gauge", 1, 120],
    ["an overspent budget", 1.8, 120],
    ["a negative fraction", -1, 0],
  ])("should bound the lit cells when given %s", (_, fraction, expected) => {
    // Act
    const lit = litCells(fraction);

    // Assert
    expect(lit).toBe(expected);
  });

  it("should end with a full turn of nothing when the gauge is drawn", () => {
    // Act
    const lengths = gaugeDashes(100, 2).split(" ");

    // Assert
    expect(lengths).toEqual(["3.3", "1.9", "3.3", "1.9", "0.0", "628.3"]);
  });

  it("should start at the top and turn clockwise when an arc is drawn", () => {
    // Act
    const path = arcPath(100, 0, 90);

    // Assert
    expect(path).toBe("M0.0 -100.0A100 100 0 0 1 100.0 0.0");
  });

  it("should use the large arc when it covers more than half a turn", () => {
    // Act
    const path = arcPath(100, 0, 270);

    // Assert
    expect(path).toContain("A100 100 0 1 1");
  });

  it("should draw the same wave when called twice", () => {
    // Act
    const [first, second] = [wavePath(136, 30, 60), wavePath(136, 30, 60)];

    // Assert
    expect(first).toBe(second);
  });
});
