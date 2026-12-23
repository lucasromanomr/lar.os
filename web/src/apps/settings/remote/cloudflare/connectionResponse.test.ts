import { expect, it } from "vitest";
import { parseConnectionResponse, signInUrl } from "./connectionResponse";

it("reads and decodes only the callback fields", () => {
  expect(parseConnectionResponse(" state=example-state&code=example%2Bcode&iss=https%3A%2F%2Fexample.com&other=ignored ")).toEqual({
    state: "example-state", code: "example+code", iss: "https://example.com",
  });
  expect(parseConnectionResponse("error=access_denied&state=example-state")).toEqual({ error: "access_denied", state: "example-state" });
});

it.each(["", "code=one", "state=one", "state=one&code=", "state=one&state=two&code=one",
  "state=one&code=one&code=two", "state=one&code=one&error=access_denied", "state=one&code=one&iss=a&iss=b",
  "https://example.com/?state=one&code=one"])("rejects an incomplete or ambiguous response (%s)", (text) => {
  expect(parseConnectionResponse(text)).toBeNull();
});

it.each(["http://example.com", "//example.com", "javascript:void(0)", "https://user@example.com", "/sign-in"])(
  "rejects an unsafe or relative sign-in destination (%s)", (value) => expect(signInUrl(value)).toBeNull(),
);

it("accepts an HTTPS sign-in URL", () => {
  expect(signInUrl("https://example.com/authorize")?.href).toBe("https://example.com/authorize");
});
