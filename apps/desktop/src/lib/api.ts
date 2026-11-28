// Appels typés vers les commandes Tauri (src-tauri/src/commands.rs).
// Aucune logique de format ici : le cœur Rust répond, l'UI affiche.
import { invoke } from "@tauri-apps/api/core";

export interface AppInfo {
  app_version: string;
  format_version: number;
  min_format_version: number;
}

export function appInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
}

/** Message lisible pour une erreur remontée par une commande. */
export function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return "erreur inattendue (voir le journal de l'app)";
}
