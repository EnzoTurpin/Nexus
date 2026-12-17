import { describe, expect, it } from "vitest";

import { t } from "../../src/i18n/translate";

describe("t", () => {
  it("should return the French text when the key has no placeholder", () => {
    // Arrange
    const key = "app.version.error";

    // Act
    const text = t(key);

    // Assert
    expect(text).toBe("Version indisponible");
  });

  it("should replace the placeholder when its value is given", () => {
    // Arrange
    const params = { version: "2.0.0" };

    // Act
    const text = t("app.version.ready", params);

    // Assert
    expect(text).toBe("Version 2.0.0");
  });

  it("should keep the placeholder visible when its value is missing", () => {
    // Arrange
    const params = {};

    // Act
    const text = t("app.version.ready", params);

    // Assert
    expect(text).toBe("Version {version}");
  });
});
