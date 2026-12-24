const strings = {
  en: {
    heading: "Return to LarOS",
    confirm: "Continue only if you started connecting Cloudflare in the LarOS at this address. It will be able to change your tunnels and DNS. If you did not start it, close this page.",
    destination: "Address that will receive access",
    proceed: "Continue",
    paste: "Paste this response only in the LarOS where you started Cloudflare sign-in. If you did not start it, close this page.",
    invalid: "This sign-in response is incomplete or ambiguous. Close this page and try again from LarOS if you started sign-in.",
    label: "Sign-in response",
    copy: "Copy response",
    copied: "Copied.",
    selected: "Response selected. Use your device’s copy command.",
  },
  "pt-BR": {
    heading: "Voltar ao LarOS",
    confirm: "Continue apenas se você começou a conectar a Cloudflare no LarOS deste endereço. Ele poderá alterar seus túneis e seu DNS. Se você não iniciou a conexão, feche esta página.",
    destination: "Endereço que receberá o acesso",
    proceed: "Continuar",
    paste: "Cole esta resposta apenas no LarOS em que você iniciou a conexão com a Cloudflare. Se você não iniciou a conexão, feche esta página.",
    invalid: "Esta resposta está incompleta ou ambígua. Feche a página e, se você iniciou a conexão, tente novamente no LarOS.",
    label: "Resposta da conexão",
    copy: "Copiar resposta",
    copied: "Resposta copiada.",
    selected: "Resposta selecionada. Use o comando de copiar do seu dispositivo.",
  },
};

export function target(state) {
  if (!state || !/^[A-Za-z0-9_-]{46,311}$/.test(state)) return null;
  const base64 = state.replaceAll("-", "+").replaceAll("_", "/");
  try {
    const bytes = atob(base64);
    if (bytes.charCodeAt(0) !== 1 || btoa(bytes).replace(/=+$/, "") !== base64) return null;
    const raw = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true })
      .decode(Uint8Array.from(bytes.slice(33), (byte) => byte.charCodeAt(0)));
    if (raw.length === 0 || raw.length > 200 || !/^[\x21-\x7e]+$/.test(raw)) return null;
    const url = new URL(raw);
    if (!["http:", "https:"].includes(url.protocol) || url.origin !== raw) return null;
    return localHost(url.hostname) ? raw : null;
  } catch {
    return null;
  }
}

function localHost(host) {
  if (host === "localhost" || host === "[::1]") return true;
  if (host.startsWith("[")) {
    const first = Number.parseInt(host.slice(1).split(":")[0], 16);
    return (first >= 0xfc00 && first <= 0xfdff) || (first >= 0xfe80 && first <= 0xfebf);
  }
  if (/^\d+\.\d+\.\d+\.\d+$/.test(host)) {
    const [first, second] = host.split(".").map(Number);
    return first === 127 || first === 10
      || (first === 172 && second >= 16 && second <= 31)
      || (first === 192 && second === 168)
      || (first === 169 && second === 254)
      || (first === 100 && second >= 64 && second <= 127);
  }
  const labels = host.split(".");
  if (!labels.every((label) => !label.startsWith("xn--")
    && /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/.test(label))) return false;
  return [".local", ".lan", ".home.arpa"].some((suffix) => host.endsWith(suffix));
}

function collect(query, fragment) {
  const sources = [new URLSearchParams(query), new URLSearchParams(fragment.slice(1))];
  const seen = new Set();
  for (const source of sources) {
    for (const key of source.keys()) {
      if (seen.has(key)) return null;
      seen.add(key);
    }
  }
  const params = new URLSearchParams();
  for (const key of ["code", "state", "error", "iss"]) {
    const values = sources.flatMap((source) => source.getAll(key));
    const [value] = values;
    if (value === undefined) continue;
    if (key === "error" && !/^[a-z][a-z0-9_]{0,63}$/.test(value)) continue;
    params.set(key, value);
  }
  if (!params.get("state") || !params.get("code") && !params.get("error")) return null;
  return params;
}

export function run(page) {
  if (page.top !== page.self) return;
  const { document, history, location, navigator } = page;
  const { search, hash } = location;
  history.replaceState(null, "", location.pathname);
  const params = collect(search, hash);
  const origin = target(params?.get("state"));
  const back = () => location.replace(origin + "/connect/cloudflare#" + params);
  // A refusal carries nothing to protect. A code gives access to the account, and the address in
  // `state` is only what the sign-in link said, so the person checks it first.
  if (origin !== null && !params.has("code")) {
    back();
    return;
  }

  const copy = strings[navigator.language?.toLowerCase().startsWith("pt") ? "pt-BR" : "en"];
  const get = (id) => document.getElementById(id);
  document.documentElement.lang = copy === strings.en ? "en" : "pt-BR";
  get("heading").textContent = copy.heading;
  get("card").hidden = false;
  if (origin !== null) {
    get("instructions").textContent = copy.confirm;
    get("destination").textContent = copy.destination;
    get("origin").textContent = origin;
    get("proceed").textContent = copy.proceed;
    get("proceed").addEventListener("click", back, { once: true });
    get("confirm").hidden = false;
    return;
  }
  get("instructions").textContent = params ? copy.paste : copy.invalid;
  if (!params) return;
  const result = get("result");
  const text = params.toString();
  result.textContent = text;
  get("label").textContent = copy.label;
  get("copy").textContent = copy.copy;
  get("paste").hidden = false;
  get("copy").addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(text);
      get("status").textContent = copy.copied;
    } catch {
      result.focus();
      result.select();
      get("status").textContent = copy.selected;
    }
  });
}

if (typeof window !== "undefined") run(window);
