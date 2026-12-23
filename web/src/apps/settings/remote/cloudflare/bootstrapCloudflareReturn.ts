import { captureCloudflareReturn } from "./captureCloudflareReturn";

// First entry-point import: the callback URL is cleaned before the app modules initialize.
export const cloudflareReturn = captureCloudflareReturn(window);
