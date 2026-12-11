import { describe, expect, it } from "vitest";
import { EMPTY_CHANNEL, channelInput, mailForm, mailInput, minutesToTime, timeToMinutes } from "./form";

describe("channelInput", () => {
  it("needs a name and the fields of its kind", () => {
    expect(channelInput(EMPTY_CHANNEL)).toBeNull();
    expect(channelInput({ ...EMPTY_CHANNEL, name: "Phone", botToken: "1:abc" })).toBeNull();
    expect(channelInput({ ...EMPTY_CHANNEL, name: " Phone ", botToken: " 1:abc ", chatId: "-42" })).toEqual({
      name: "Phone", kind: "telegram", minLevel: "warning", botToken: "1:abc", chatId: "-42",
    });
  });

  it("sends only the fields of the chosen kind", () => {
    const hook = channelInput({ ...EMPTY_CHANNEL, name: "HA", kind: "webhook", url: "http://ha/x", email: "ignored@x.com" });
    expect(hook).toEqual({ name: "HA", kind: "webhook", minLevel: "warning", url: "http://ha/x", format: "generic" });
    expect(channelInput({ ...EMPTY_CHANNEL, name: "Me", kind: "email", email: "me@x.com" })?.email).toBe("me@x.com");
  });
});

describe("mail form", () => {
  it("starts with STARTTLS on 587 and leaves the password out when empty", () => {
    const form = mailForm(null);
    expect(form.port).toBe("587");
    expect(mailInput(form)).toBeNull();
    expect(mailInput({ ...form, host: "smtp.x.com", from: "lar@x.com" })).toEqual({ host: "smtp.x.com", port: 587, security: "starttls", from: "lar@x.com" });
  });

  it("refuses bad ports and keeps a typed password", () => {
    const form = { ...mailForm(null), host: "h", from: "a@b.co", password: "pw" };
    expect(mailInput({ ...form, port: "70000" })).toBeNull();
    expect(mailInput(form)?.password).toBe("pw");
  });

  it("fills in from what is saved, without the password", () => {
    const form = mailForm({ host: "h", port: 465, security: "tls", username: "me", hasPassword: true, from: "a@b.co" });
    expect(form).toEqual({ host: "h", port: "465", security: "tls", username: "me", password: "", from: "a@b.co" });
  });
});

describe("times", () => {
  it("convert both ways", () => {
    expect(timeToMinutes("22:30")).toBe(1350);
    expect(timeToMinutes("24:00")).toBeNull();
    expect(timeToMinutes("7:00")).toBeNull();
    expect(minutesToTime(420)).toBe("07:00");
  });
});
