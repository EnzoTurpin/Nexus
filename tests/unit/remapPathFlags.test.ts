import { describe, expect, it } from "vitest";

import { remapPathFlags, RUSTFLAGS_SEPARATOR } from "../../scripts/remap-path-flags.mjs";

const PATHS = {
  homeDir: "C:\\Users\\Jean Dupont",
  cargoHome: "C:\\Users\\Jean Dupont\\.cargo",
  workspaceRoot: "C:\\Users\\Jean Dupont\\Desktop\\Nexus",
};

describe("remapPathFlags", () => {
  it("should remap the home, Cargo and workspace folders when given the build paths", () => {
    // Arrange
    const paths = PATHS;

    // Act
    const flags = remapPathFlags(paths).split(RUSTFLAGS_SEPARATOR);

    // Assert
    expect(flags).toEqual([
      "--remap-path-prefix=C:\\Users\\Jean Dupont=~",
      "--remap-path-prefix=C:\\Users\\Jean Dupont\\.cargo=/cargo",
      "--remap-path-prefix=C:\\Users\\Jean Dupont\\Desktop\\Nexus=/nexus",
    ]);
  });

  it("should keep spaces inside each flag when a path contains spaces", () => {
    // Arrange
    const paths = PATHS;

    // Act
    const encoded = remapPathFlags(paths);

    // Assert
    expect(encoded.split(RUSTFLAGS_SEPARATOR)).toHaveLength(3);
  });
});
