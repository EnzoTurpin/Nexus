import { describe, expect, it } from "vitest";

import manifest from "../../Cargo.toml?raw";
import { isExpectedVoiceLibrary, VOICE_LIBRARY_ARCHIVE } from "../../scripts/voice-library.mjs";

describe("voiceLibrary", () => {
  it("should refuse the archive when its content differs", () => {
    // Arrange
    const modified = new TextEncoder().encode("archive modifiée");

    // Act
    const accepted = isExpectedVoiceLibrary(modified);

    // Assert
    expect(accepted).toBe(false);
  });

  it("should name the version of the workspace when sherpa-onnx is pinned", () => {
    // Act
    const version = /^sherpa-onnx = "=(.+)"$/m.exec(manifest)?.[1];

    // Assert
    expect(VOICE_LIBRARY_ARCHIVE).toContain(`-v${version ?? "absente"}-`);
  });
});
