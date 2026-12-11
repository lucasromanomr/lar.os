// Mock of `/api/v1/factory-reset`: the password `wrong-password` is refused, any other starts it.
import { failure, json, type MockRoute } from "./respond";

/** Answers the factory reset route. Nothing restarts in the mock, so the screen waits until it gives up. */
export const factoryResetMock: MockRoute = (method, url, body) => {
  if (url.pathname !== "/api/v1/factory-reset" || method !== "POST") return undefined;
  if ((body as { password?: string } | undefined)?.password === "wrong-password") {
    return failure(400, "factory_reset_wrong_password", "the password does not match the signed-in account");
  }
  return json(202, { backup: "factory-reset-20261211T000000Z" });
};
