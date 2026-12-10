// The made-up store apps of the mock backend (`VITE_MOCK=1`), shared by the Store and job mocks.

export type Seed = [id: string, name: string, category: string, tagline: string, webPort: number | null];

export const SEEDS: Seed[] = [
  ["photo-vault", "Photo Vault", "Media", "Back up every photo from your phone", 2283],
  ["movie-night", "Movie Night", "Media", "Stream your films to any screen", 8096],
  ["tunes", "Tunes", "Media", "Your music library, everywhere", 4533],
  ["notes-hub", "Notes Hub", "Productivity", "Notes and to-dos that sync", 3010],
  ["doc-box", "Doc Box", "Productivity", "Scan, tag and find your papers", 8000],
  ["home-brain", "Home Brain", "Home", "Lights, sensors and routines in one place", 8123],
  ["dns-shield", "DNS Shield", "Networking", "Block ads for the whole house", 3000],
  ["tunnel", "Tunnel", "Networking", "Reach home from anywhere", null],
  ["chat-local", "Chat Local", "AI", "Run language models on your own server", 3080],
  ["pennies", "Pennies", "Finance", "Budgets without a cloud", 5006],
];

/** The store name of app `id`, or the id itself for apps the store does not have. */
export function seedName(id: string): string {
  return SEEDS.find(([seed]) => seed === id)?.[1] ?? id;
}
