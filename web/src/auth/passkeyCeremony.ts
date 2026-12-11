// The browser side of passkeys: turning the server's base64url options into
// `navigator.credentials` calls and the answers back into base64url.
import type { PasskeySignInDto } from "@/api/generated/PasskeySignInDto";
import type { PasskeySignInOptionsDto } from "@/api/generated/PasskeySignInOptionsDto";
import type { RegistrationOptionsDto } from "@/api/generated/RegistrationOptionsDto";

/** Bytes from unpadded base64url. */
export function fromBase64Url(text: string): Uint8Array<ArrayBuffer> {
  const base64 = text.replace(/-/g, "+").replace(/_/g, "/");
  const binary = atob(base64 + "=".repeat((4 - (base64.length % 4)) % 4));
  return Uint8Array.from(binary, (c) => c.charCodeAt(0));
}

/** Unpadded base64url of bytes. */
export function toBase64Url(bytes: ArrayBuffer | Uint8Array): string {
  const array = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  let binary = "";
  for (const byte of array) binary += String.fromCharCode(byte);
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

/** Whether this page can use passkeys at all: a secure context with WebAuthn. */
export function passkeysAvailable(): boolean {
  return globalThis.isSecureContext === true && typeof globalThis.PublicKeyCredential === "function";
}

/** The user closed the passkey sheet or let it time out: not an error worth showing. */
export function isCancelled(error: unknown): boolean {
  return error instanceof DOMException && (error.name === "NotAllowedError" || error.name === "AbortError");
}

/** Asks the device for a new passkey; answers the fields `register` needs. */
export async function createPasskey(options: RegistrationOptionsDto) {
  const credential = await navigator.credentials.create({
    publicKey: {
      challenge: fromBase64Url(options.challenge),
      rp: { id: options.rpId, name: "LarOS" },
      user: { id: fromBase64Url(options.userId), name: options.userName, displayName: options.userName },
      pubKeyCredParams: options.algorithms.map((alg) => ({ type: "public-key" as const, alg })),
      excludeCredentials: options.exclude.map((id) => ({ type: "public-key" as const, id: fromBase64Url(id) })),
      authenticatorSelection: { residentKey: "required", requireResidentKey: true, userVerification: "required" },
      attestation: "none",
      timeout: 120_000,
    },
  }) as PublicKeyCredential | null;
  if (!credential) throw new DOMException("no passkey", "NotAllowedError");
  const response = credential.response as AuthenticatorAttestationResponse;
  return { clientDataJson: toBase64Url(response.clientDataJSON), attestationObject: toBase64Url(response.attestationObject) };
}

/** Asks the device to sign in with one of its passkeys for this name. */
export async function signInWithPasskey(options: PasskeySignInOptionsDto): Promise<PasskeySignInDto> {
  const credential = await navigator.credentials.get({
    publicKey: { challenge: fromBase64Url(options.challenge), rpId: options.rpId, userVerification: "required", timeout: 120_000 },
  }) as PublicKeyCredential | null;
  if (!credential) throw new DOMException("no passkey", "NotAllowedError");
  const response = credential.response as AuthenticatorAssertionResponse;
  return {
    ceremony: options.ceremony,
    credentialId: toBase64Url(credential.rawId),
    clientDataJson: toBase64Url(response.clientDataJSON),
    authenticatorData: toBase64Url(response.authenticatorData),
    signature: toBase64Url(response.signature),
    userHandle: response.userHandle ? toBase64Url(response.userHandle) : null,
  };
}
