import type { ArchiveOverview, EntryRow, LibraryItem } from "../lib/api";

export const overview: ArchiveOverview = {
  format_version: 1,
  files: 3,
  logical_bytes: 4_800_000,
  archive_bytes: 1_100_000,
  unique_chunks: 4,
  dedup_saved_bytes: 300_000,
  parity_bytes: 20_000,
  parity_percent: 4.2,
  ratio: 2.35,
  archive_root: "ab12cd34ef567890ab12cd34ef567890ab12cd34ef567890ab12cd34ef567890",
};

export const entries: EntryRow[] = [
  { path: "saves/slot1/data.bin", size: 300_000, chunks: 3, root: "11".repeat(32) },
  { path: "readme.txt", size: 20, chunks: 1, root: "22".repeat(32) },
  { path: "saves/copie.bin", size: 300_000, chunks: 3, root: "33".repeat(32) },
];

export const readable: LibraryItem = {
  path: "/archives/jeux.vault",
  name: "jeux.vault",
  overview,
  error: null,
  last_check: null,
  stale: false,
  status: "unchecked",
};

export const missing: LibraryItem = {
  path: "/archives/photos.vault",
  name: "photos.vault",
  overview: null,
  error: "impossible d'ouvrir « /archives/photos.vault » : E/S",
  last_check: null,
  stale: false,
  status: "unreadable",
};
