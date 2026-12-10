import { describe, expect, it } from "vitest";
import { EMPTY_SOURCE, convertRequest, formRequest, parseEnvLine, parsePortLine, parseVolumeLine } from "./customSource";

const form = { ...EMPTY_SOURCE.form, image: "nginx:alpine" };

describe("custom app sources", () => {
  it("parses list lines", () => {
    expect(parsePortLine("8080:80")).toEqual({ host: 8080, container: 80, udp: false });
    expect(parsePortLine("53:53/udp")).toEqual({ host: 53, container: 53, udp: true });
    expect(parsePortLine("80")).toBeNull();
    expect(parsePortLine("0:80")).toBeNull();
    expect(parseVolumeLine("/DATA/a:/a:ro")).toEqual({ host: "/DATA/a", container: "/a", readOnly: true });
    expect(parseVolumeLine("cache:/cache")).toEqual({ host: "cache", container: "/cache", readOnly: false });
    expect(parseVolumeLine("/a:b")).toBeNull();
    expect(parseVolumeLine("/a:/b:x")).toBeNull();
    expect(parseEnvLine("TZ=America/Sao_Paulo")).toEqual({ name: "TZ", value: "America/Sao_Paulo" });
    expect(parseEnvLine("A=b=c")).toEqual({ name: "A", value: "b=c" });
    expect(parseEnvLine("=x")).toBeNull();
  });

  it("builds a form request with only the fields set", () => {
    const req = formRequest({ ...form, ports: "8080:80\n\n", env: "A=1", memoryMib: "256", restart: "always" });
    expect(req).toEqual({
      image: "nginx:alpine",
      ports: [{ host: 8080, container: 80, udp: false }],
      volumes: [],
      env: [{ name: "A", value: "1" }],
      restart: "always",
      memoryMib: 256,
    });
    expect(formRequest({ ...form, image: "" })).toBe("installed.custom.error.image");
    expect(formRequest({ ...form, ports: "x" })).toBe("installed.custom.error.ports");
    expect(formRequest({ ...form, volumes: "relative" })).toBe("installed.custom.error.volumes");
    expect(formRequest({ ...form, env: "1A=b" })).toBe("installed.custom.error.env");
    expect(formRequest({ ...form, memoryMib: "2" })).toBe("installed.custom.error.memory");
  });

  it("checks each source before sending", () => {
    const draft = { ...EMPTY_SOURCE, compose: "services:\n  a:\n    image: x", url: " https://a.io/c.yml ", command: "sudo docker run -d nginx", form };
    expect(convertRequest("compose", draft)).toEqual({ kind: "compose", compose: draft.compose });
    expect(convertRequest("url", draft)).toEqual({ kind: "url", url: "https://a.io/c.yml" });
    expect(convertRequest("dockerRun", draft)).toEqual({ kind: "dockerRun", command: draft.command });
    expect(convertRequest("form", draft)).toMatchObject({ kind: "form", form: { image: "nginx:alpine" } });
    expect(convertRequest("url", { ...draft, url: "http://a.io" })).toBe("installed.custom.error.url");
    expect(convertRequest("dockerRun", { ...draft, command: "docker ps" })).toBe("installed.custom.error.command");
    expect(convertRequest("compose", EMPTY_SOURCE)).toBe("installed.custom.error.compose");
  });
});
