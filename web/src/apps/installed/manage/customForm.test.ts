import { describe, expect, it } from "vitest";
import { idFromName, toRequest, validateCustom, type CustomForm } from "./customForm";

const good: CustomForm = { id: "my-notes", name: "My Notes", webPort: "8080", compose: "services:\n  web:\n    image: nginx\n" };

describe("custom app form", () => {
  it("accepts a valid form", () => {
    expect(validateCustom(good)).toEqual({});
  });

  it("flags each bad field", () => {
    const errors = validateCustom({ id: "My_Notes", name: " ", webPort: "99999", compose: "image: nginx" });
    expect(errors).toEqual({
      id: "installed.custom.error.id",
      name: "installed.custom.error.name",
      webPort: "installed.custom.error.port",
      compose: "installed.custom.error.compose",
    });
  });

  it("limits the name to the server's 64 characters", () => {
    expect(validateCustom({ ...good, name: "a".repeat(64) })).toEqual({});
    expect(validateCustom({ ...good, name: "ã".repeat(64) })).toEqual({});
    expect(validateCustom({ ...good, name: "a".repeat(65) }).name).toBe("installed.custom.error.name");
  });

  it("allows no web port", () => {
    expect(validateCustom({ ...good, webPort: "" })).toEqual({});
    expect(toRequest({ ...good, webPort: "" })).not.toHaveProperty("webPort");
  });

  it("derives an id from the name", () => {
    expect(idFromName("  My Notes 2! ")).toBe("my-notes-2");
    expect(idFromName("Ação")).toBe("a-o");
  });

  it("builds the request", () => {
    expect(toRequest(good)).toEqual({ id: "my-notes", name: "My Notes", compose: good.compose, webPort: 8080 });
  });
});
