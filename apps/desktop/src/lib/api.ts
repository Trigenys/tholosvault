// Appels typés vers les commandes Tauri (src-tauri/src/commands.rs).
// Aucune logique de format ici : le cœur Rust répond, l'UI affiche.
import { Channel, invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";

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

/** Opération qui a produit le dernier contrôle (`library::CheckSource`). */
export type CheckSource = "quick_check" | "full_check" | "repair";

/** Dernier contrôle rangé dans la bibliothèque (`library::LastCheck`). */
export interface LastCheck {
  /** Fin du contrôle, en secondes depuis l'époque Unix. */
  at: number;
  source: CheckSource;
  healthy: boolean;
  repairable: boolean;
  damaged_chunks: number;
  affected_files: number;
  file_len: number;
  file_modified_ms: number;
}

/** État affiché dans « Mes archives » (`library::ArchiveStatus`). */
export type ArchiveStatus = "healthy" | "needs_repair" | "unchecked" | "unreadable";

export interface LibraryItem {
  path: string;
  name: string;
  overview: ArchiveOverview | null;
  error: string | null;
  /** Dernier contrôle ou dernière réparation connus. */
  last_check: LastCheck | null;
  /** Vrai si le fichier a changé depuis `last_check`. */
  stale: boolean;
  status: ArchiveStatus;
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

export interface FolderStats {
  files: number;
  bytes: number;
}

/** Type de contenu (`vault_core::ContentProfile`). */
export type ContentProfile = "mixed" | "documents" | "compressed";

export interface CreateRequest {
  source: string;
  dest: string;
  profile: ContentProfile;
  reservePercent: number;
  replace: boolean;
}

export interface CreatedArchive {
  files: number;
  input_bytes: number;
  archive_bytes: number;
  parity_bytes: number;
  item: LibraryItem;
}

export function folderStats(path: string): Promise<FolderStats> {
  return invoke<FolderStats>("folder_stats", { path });
}

/** Étape de la création (`create::CreateStep`). */
export type CreateStep = "reading" | "tables" | "reserve" | "finishing";

/** Bilan de construction (`create::CreateSummary`). */
export interface CreateSummary {
  files: number;
  input_bytes: number;
  archive_bytes: number;
  parity_bytes: number;
  elapsed_ms: number;
}

/** Événement de progression d'une création (`create::CreateEvent`). */
export type CreateEvent =
  | { event: "started"; files: number; bytes: number; steps: CreateStep[] }
  | { event: "progress"; files_done: number; files: number; bytes_done: number; bytes: number }
  | { event: "step"; step: CreateStep }
  | { event: "finished"; summary: CreateSummary }
  | { event: "cancelled"; bytes_done: number };

/** Crée une archive ; `null` si la personne a arrêté la création. */
export function archiveCreate(
  request: CreateRequest,
  onEvent?: (event: CreateEvent) => void,
): Promise<CreatedArchive | null> {
  if (!onEvent) return invoke<CreatedArchive | null>("archive_create", { request });
  const channel = new Channel<CreateEvent>(onEvent);
  return invoke<CreatedArchive | null>("archive_create", { request, onEvent: channel });
}

/** Demande l'arrêt de la création vers `dest` ; faux si aucune ne tourne. */
export function archiveCreateCancel(dest: string): Promise<boolean> {
  return invoke<boolean>("archive_create_cancel", { dest });
}

/** Sélecteur de dossier système ; `null` si la personne annule. */
export async function pickFolder(): Promise<string | null> {
  const selected = await open({ multiple: false, directory: true, title: "Choisir le dossier à archiver" });
  return typeof selected === "string" ? selected : null;
}

/** Dialogue « Enregistrer sous » ; le système confirme lui-même un remplacement. */
export async function pickArchiveDestination(defaultPath: string): Promise<string | null> {
  const selected = await save({
    title: "Enregistrer l'archive",
    defaultPath,
    filters: [{ name: "Archive tholosvault", extensions: ["vault"] }],
  });
  return typeof selected === "string" ? selected : null;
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

/** Mode de contrôle (`check::CheckMode`). */
export type CheckMode = "quick" | "full";

/** Bilan d'un contrôle (`check::CheckReport`). */
export interface CheckReport {
  mode: CheckMode;
  escalated: boolean;
  chunk_count: number;
  chunks_checked: number;
  damaged_chunks: number[];
  affected_files: string[];
  archive_root_ok: boolean;
  healthy: boolean;
  repairable: boolean;
  has_parity: boolean;
  damaged_parity_shards: number;
  damaged_trailer_copies: number;
  elapsed_ms: number;
  message: string;
}

/** Événement de progression d'un contrôle (`check::CheckEvent`). */
export type CheckEvent =
  | { event: "started"; mode: CheckMode; chunk_count: number; planned: number }
  | { event: "progress"; done: number; planned: number; checked: number[]; damaged: number[] }
  | { event: "finished"; report: CheckReport }
  | { event: "cancelled"; done: number };

/** Contrôle une archive ; `null` si la personne a annulé. */
export function archiveCheck(
  path: string,
  mode: CheckMode,
  onEvent: (event: CheckEvent) => void,
): Promise<CheckReport | null> {
  const channel = new Channel<CheckEvent>(onEvent);
  return invoke<CheckReport | null>("archive_check", { path, mode, onEvent: channel });
}

/** Demande l'arrêt du contrôle en cours ; faux si aucun ne tourne. */
export function archiveCheckCancel(path: string): Promise<boolean> {
  return invoke<boolean>("archive_check_cancel", { path });
}

/** Fichier non extrait (`extract::ExtractFailure`). */
export interface ExtractFailure {
  path: string;
  reason: string;
}

/** Bilan d'une extraction (`extract::ExtractReport`). */
export interface ExtractReport {
  dest: string;
  files_total: number;
  extracted: number;
  up_to_date: number;
  failed: ExtractFailure[];
  bytes_written: number;
  elapsed_ms: number;
  ok: boolean;
  message: string;
}

/** Événement de progression d'une extraction (`extract::ExtractEvent`). */
export type ExtractEvent =
  | { event: "started"; files_total: number; bytes_total: number }
  | {
      event: "progress";
      files_done: number;
      files_total: number;
      bytes_done: number;
      bytes_total: number;
      current: string;
    }
  | { event: "finished"; report: ExtractReport }
  | { event: "cancelled"; files_done: number; bytes_done: number };

/**
 * Extrait tout ou partie d'une archive dans `dest` ; `selection` vide : toute l'archive.
 * `null` si la personne a arrêté l'extraction.
 */
export function archiveExtract(
  path: string,
  dest: string,
  selection: string[],
  onEvent: (event: ExtractEvent) => void,
): Promise<ExtractReport | null> {
  const channel = new Channel<ExtractEvent>(onEvent);
  return invoke<ExtractReport | null>("archive_extract", { path, dest, selection, onEvent: channel });
}

/** Demande l'arrêt de l'extraction en cours ; faux si aucune ne tourne. */
export function archiveExtractCancel(path: string): Promise<boolean> {
  return invoke<boolean>("archive_extract_cancel", { path });
}

/** Sélecteur de dossier système pour « Extraire… » ; `null` si la personne annule. */
export async function pickExtractFolder(): Promise<string | null> {
  const selected = await open({ multiple: false, directory: true, title: "Choisir où extraire les fichiers" });
  return typeof selected === "string" ? selected : null;
}

/** Demande de réparation (`repair::RepairRequest`). */
export interface RepairRequest {
  path: string;
  /** Copier l'archive à côté avant toute écriture. */
  backup: boolean;
}

/** Issue d'une réparation (`repair::RepairStatus`). */
export type RepairStatus = "nothing_to_do" | "repaired" | "unrepairable";

/** Bilan de l'écran « Réparer » (`repair::RepairOutcome`). */
export interface RepairOutcome {
  status: RepairStatus;
  damaged_chunks: number[];
  repaired_files: string[];
  unrecoverable_files: string[];
  patched_shards: number;
  trailer_copies_restored: number;
  healthy_after: boolean;
  backup_path: string | null;
  message: string;
}

/** Répare par la réserve de secours locale (non annulable). */
export function archiveRepair(request: RepairRequest): Promise<RepairOutcome> {
  return invoke<RepairOutcome>("archive_repair", { request });
}

/** État du composant d'ouverture (`driver::DriverState`). */
export type DriverState = "ready" | "missing" | "unsupported";

/** Bilan de détection du composant d'ouverture (`driver::DriverStatus`). */
export interface DriverStatus {
  state: DriverState;
  os: string;
  driver: string | null;
  message: string;
  install_hint: string | null;
  install_url: string | null;
  detail: string | null;
}

/** Archive ouverte comme un lecteur (`mount::MountInfo`). */
export interface MountInfo {
  path: string;
  mountpoint: string;
  read_only: boolean;
  backend: string;
  files: number;
  bytes: number;
  mounted_at: number;
}

/** Bilan d'une fermeture (`mount::UnmountOutcome`). */
export interface UnmountOutcome {
  path: string;
  mountpoint: string;
  removed_mountpoint: boolean;
  message: string;
}

/** Détecte le composant d'ouverture, sans rien ouvrir. */
export function mountDriverStatus(): Promise<DriverStatus> {
  return invoke<DriverStatus>("mount_driver_status");
}

/** Ouvre une archive comme un lecteur, en lecture seule ; `mountpoint` nul : choisi par l'app. */
export function archiveMount(path: string, mountpoint: string | null): Promise<MountInfo> {
  return invoke<MountInfo>("archive_mount", { request: { path, mountpoint } });
}

/** Ferme le lecteur d'une archive. */
export function archiveUnmount(path: string): Promise<UnmountOutcome> {
  return invoke<UnmountOutcome>("archive_unmount", { path });
}

/** Ouvre la page d'installation officielle du composant d'ouverture ; renvoie son adresse. */
export function driverOpenInstallPage(): Promise<string> {
  return invoke<string>("driver_open_install_page");
}

/** Où en est l'accueil du premier lancement (`first_run::FirstRunStatus`). */
export interface FirstRunStatus {
  completed: boolean;
  completed_at: number | null;
}

export function firstRunStatus(): Promise<FirstRunStatus> {
  return invoke<FirstRunStatus>("first_run_status");
}

/** Marque l'accueil comme terminé (idempotent). */
export function firstRunComplete(): Promise<FirstRunStatus> {
  return invoke<FirstRunStatus>("first_run_complete");
}

/** Ouvre le lecteur d'une archive ouverte dans le gestionnaire de fichiers ; renvoie l'emplacement. */
export function mountReveal(path: string): Promise<string> {
  return invoke<string>("mount_reveal", { path });
}

/** Archives ouvertes comme lecteurs. */
export function mountsList(): Promise<MountInfo[]> {
  return invoke<MountInfo[]>("mounts_list");
}

/** Réglages persistés (`settings::Settings`). */
export interface Settings {
  default_profile: ContentProfile;
  default_reserve_percent: number;
  mount_dir: string | null;
  /** Statistiques d'usage anonymes : désactivées par défaut. */
  usage_statistics: boolean;
}

export function settingsGet(): Promise<Settings> {
  return invoke<Settings>("settings_get");
}

/** Enregistre les réglages après validation par le cœur ; renvoie ce qui a été enregistré. */
export function settingsUpdate(settings: Settings): Promise<Settings> {
  return invoke<Settings>("settings_update", { settings });
}

/** Nature d'une entrée d'historique (`history::HistoryKind`). */
export type HistoryKind =
  | "created"
  | "create_cancelled"
  | "checked"
  | "repaired"
  | "extracted"
  | "extract_cancelled"
  | "opened"
  | "closed";

/** Une ligne de l'historique (`history::HistoryEntry`). */
export interface HistoryEntry {
  /** Date, en secondes depuis l'époque Unix. */
  at: number;
  kind: HistoryKind;
  path: string;
  name: string;
  /** Faux si l'action a révélé un problème. */
  ok: boolean;
  message: string;
}

/** Historique, du plus récent au plus ancien. */
export function historyList(limit?: number): Promise<HistoryEntry[]> {
  return invoke<HistoryEntry[]>("history_list", { limit: limit ?? null });
}

/** Fichier de diagnostic enregistré (`diagnostics::DiagnosticExport`). */
export interface DiagnosticExport {
  path: string;
  bytes: number;
}

/**
 * Aperçu du fichier de diagnostic (`diagnostics::DiagnosticReport`), sans secrets :
 * l'UI l'affiche tel quel pour relecture, sans l'interpréter.
 */
export function diagnosticsReport(): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>("diagnostics_report");
}

/** Enregistre le fichier de diagnostic dans `dest`. */
export function diagnosticsExport(dest: string): Promise<DiagnosticExport> {
  return invoke<DiagnosticExport>("diagnostics_export", { dest });
}

/** Dialogue « Enregistrer sous » du fichier de diagnostic ; `null` si la personne annule. */
export async function pickDiagnosticDestination(): Promise<string | null> {
  const selected = await save({
    title: "Enregistrer le fichier de diagnostic",
    defaultPath: "tholosvault-diagnostic.json",
    filters: [{ name: "Fichier de diagnostic", extensions: ["json"] }],
  });
  return typeof selected === "string" ? selected : null;
}

/** Message lisible pour une erreur remontée par une commande. */
export function errorMessage(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return "erreur inattendue (voir le journal de l'app)";
}
