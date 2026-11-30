// Appels typés vers les commandes Tauri (src-tauri/src/commands.rs).
// Aucune logique de format ici : le cœur Rust répond, l'UI affiche.
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

export interface AppInfo {
  app_version: string;
  format_version: number;
  min_format_version: number;
}

export interface ArchiveOverview {
  format_version: number;
  files: number;
  logical_bytes: number;
  archive_bytes: number;
  unique_chunks: number;
  dedup_saved_bytes: number;
  parity_bytes: number;
  parity_percent: number;
  ratio: number | null;
  archive_root: string;
}

export interface EntryRow {
  path: string;
  size: number;
  chunks: number;
  root: string;
}

export interface LibraryItem {
  path: string;
  name: string;
  overview: ArchiveOverview | null;
  error: string | null;
}

export function appInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
}

export function archiveOverview(path: string): Promise<ArchiveOverview> {
  return invoke<ArchiveOverview>("archive_overview", { path });
}

export function listEntries(path: string): Promise<EntryRow[]> {
  return invoke<EntryRow[]>("list_entries", { path });
}

export function libraryList(): Promise<LibraryItem[]> {
  return invoke<LibraryItem[]>("library_list");
}

export function libraryAdd(path: string): Promise<LibraryItem> {
  return invoke<LibraryItem>("library_add", { path });
}

export function libraryRemove(path: string): Promise<void> {
  return invoke<void>("library_remove", { path });
}

/** Sélecteur de fichier système ; `null` si la personne annule. */
export async function pickArchive(): Promise<string | null> {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "Ouvrir une archive tholosvault",
    filters: [
      { name: "Archive tholosvault", extensions: ["vault", "tholos"] },
      { name: "Tous les fichiers", extensions: ["*"] },
    ],
  });
  return typeof selected === "string" ? selected : null;
}

/** Message lisible pour une erreur remontée par une commande. */
export function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return "erreur inattendue (voir le journal de l'app)";
}
