import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import type { DriverStatus, HistoryEntry, Settings as SettingsData } from "../lib/api";
import Settings, { isSameDay, versionLine } from "./Settings";

// Libellés de référence : docs/produit/maquette-desktop.md (écran 8 et vocabulaire).
const JARGON = /parité|racine|monter|journal|logs|paramètres|winfsp/i;

const ready: DriverStatus = {
  state: "ready",
  os: "linux",
  driver: "fuse3",
  message: "Le composant d'ouverture est installé.",
  install_hint: null,
  install_url: null,
  detail: null,
};

const defaults: SettingsData = {
  default_profile: "mixed",
  default_reserve_percent: 5,
  mount_dir: null,
  usage_statistics: false,
  preferred_drive_letter: null,
  speed: "auto",
  check_updates_at_startup: true,
};

function at(hours: number, minutes: number, daysAgo = 0): number {
  const d = new Date();
  d.setDate(d.getDate() - daysAgo);
  d.setHours(hours, minutes, 0, 0);
  return Math.floor(d.getTime() / 1000);
}

const history: HistoryEntry[] = [
  { at: at(0, 5), kind: "repaired", path: "/a/photos.vault", name: "photos.vault", ok: false, message: "Réparation : 1 fichier non récupérable." },
  { at: at(0, 2), kind: "opened", path: "/a/jeux.vault", name: "jeux.vault", ok: true, message: "Ouverte comme un lecteur, en lecture seule (3 fichiers)." },
  { at: at(23, 0, 1), kind: "closed", path: "/a/jeux.vault", name: "jeux.vault", ok: true, message: "Lecteur fermé." },
];

function setup(
  over: Partial<Record<string, (args: Record<string, unknown>) => unknown>> = {},
  driver: DriverStatus = ready,
) {
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  mockIPC((cmd, raw) => {
    const args = (raw ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args });
    if (over[cmd]) return over[cmd]!(args);
    if (cmd === "settings_get") return defaults;
    if (cmd === "settings_update") return args.settings;
    if (cmd === "history_list") return history;
    if (cmd === "diagnostics_report") return { schema: "tholos-desktop-diagnostic/1", archives: [{ name: "jeux.vault" }] };
    if (cmd === "plugin:dialog|save") return "/home/ana/tholosvault-diagnostic.json";
    if (cmd === "diagnostics_export") return { path: args.dest, bytes: 2_400 };
    throw new Error(`commande inattendue : ${cmd}`);
  });
  const onCheckDriver = vi.fn();
  render(<Settings version="0.1.0" driver={driver} driverError={null} onCheckDriver={onCheckDriver} />);
  return { calls, onCheckDriver };
}

describe("Réglages et aide", () => {
  it("affiche les sections de la maquette, l'état du composant et la version", async () => {
    const { onCheckDriver } = setup();
    expect(screen.getByRole("heading", { name: "Réglages" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Ouverture comme lecteur" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Vie privée et mises à jour" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Aide et support" })).toBeInTheDocument();
    expect(screen.getByText("Composant fuse3 installé et prêt")).toBeInTheDocument();
    expect(screen.getByText("Version 0.1.0")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Vérifier" }));
    expect(onCheckDriver).toHaveBeenCalled();
    await screen.findByText(/Ouverte comme un lecteur/);
    expect(document.body.textContent).not.toMatch(JARGON);
  });

  it("statistiques désactivées par défaut, activées seulement par la personne et enregistrées", async () => {
    const { calls } = setup();
    const box = await screen.findByRole("checkbox", { name: /statistiques anonymes/ });
    await vi.waitFor(() => expect(box).toBeEnabled());
    expect(box).not.toBeChecked();
    fireEvent.click(box);
    await vi.waitFor(() => expect(box).toBeChecked());
    expect(calls.filter((c) => c.cmd === "settings_update").map((c) => c.args.settings)).toEqual([
      { ...defaults, usage_statistics: true },
    ]);
  });

  it("« Vitesse » propose les trois choix de la maquette et enregistre celui de la personne", async () => {
    const { calls } = setup();
    expect(screen.getByRole("heading", { name: "Performances" })).toBeInTheDocument();
    const speed = await screen.findByRole("combobox", { name: /Vitesse/ });
    await vi.waitFor(() => expect(speed).toBeEnabled());
    expect(speed).toHaveValue("auto");
    expect(within(speed).getAllByRole("option").map((o) => o.textContent)).toEqual([
      "Automatique",
      "Économiser l’ordinateur",
      "Le plus vite possible",
    ]);
    expect(screen.getByText("L’app s’adapte à votre ordinateur.")).toBeInTheDocument();
    fireEvent.change(speed, { target: { value: "economy" } });
    await vi.waitFor(() => expect(speed).toHaveValue("economy"));
    expect(calls.filter((c) => c.cmd === "settings_update").map((c) => c.args.settings)).toEqual([
      { ...defaults, speed: "economy" },
    ]);
  });

  it("« Chercher les mises à jour au démarrage » est coché par défaut et se décoche", async () => {
    const { calls } = setup();
    const box = await screen.findByRole("checkbox", { name: "Chercher les mises à jour au démarrage" });
    await vi.waitFor(() => expect(box).toBeEnabled());
    expect(box).toBeChecked();
    fireEvent.click(box);
    await vi.waitFor(() => expect(box).not.toBeChecked());
    expect(calls.filter((c) => c.cmd === "settings_update").map((c) => c.args.settings)).toEqual([
      { ...defaults, check_updates_at_startup: false },
    ]);
  });

  it("« Lettre proposée » n'apparaît pas hors Windows (l'archive s'ouvre dans un dossier)", async () => {
    setup();
    await screen.findByRole("combobox", { name: /Vitesse/ });
    expect(screen.queryByRole("combobox", { name: "Lettre proposée" })).not.toBeInTheDocument();
  });

  it("« Lettre proposée » sous Windows : la première libre par défaut, puis la lettre choisie, puis retour", async () => {
    const windows: DriverStatus = { ...ready, os: "windows", driver: "WinFsp" };
    const { calls } = setup({}, windows);
    const letter = await screen.findByRole("combobox", { name: "Lettre proposée" });
    await vi.waitFor(() => expect(letter).toBeEnabled());
    expect(letter).toHaveValue("");
    const options = within(letter).getAllByRole("option").map((o) => o.textContent);
    expect(options[0]).toBe("La première libre");
    expect(options.slice(1, 3)).toEqual(["E:", "F:"]);
    expect(options).toHaveLength(23);
    fireEvent.change(letter, { target: { value: "T:" } });
    await vi.waitFor(() => expect(letter).toHaveValue("T:"));
    fireEvent.change(letter, { target: { value: "" } });
    await vi.waitFor(() => expect(letter).toHaveValue(""));
    expect(calls.filter((c) => c.cmd === "settings_update").map((c) => c.args.settings)).toEqual([
      { ...defaults, preferred_drive_letter: "T:" },
      { ...defaults, preferred_drive_letter: null },
    ]);
  });

  it("ligne de version de la maquette selon la recherche de mise à jour", () => {
    const page = "https://github.com/Trigenys/tholosvault/releases/tag/v0.2.0";
    expect(versionLine("0.1.0", { current: "0.1.0", latest: "0.1.0", state: "up_to_date", release_url: page })).toBe(
      "Version 0.1.0 · à jour",
    );
    expect(versionLine("0.1.0", { current: "0.1.0", latest: "0.2.0", state: "available", release_url: page })).toBe(
      "Version 0.1.0 · version 0.2.0 disponible",
    );
    // Aucune version publiée, ou pas de recherche : la version seule, sans rien affirmer.
    expect(versionLine("0.1.0", { current: "0.1.0", latest: null, state: "no_release", release_url: page })).toBe(
      "Version 0.1.0",
    );
    expect(versionLine("0.1.0", null)).toBe("Version 0.1.0");
    expect(versionLine(null, null)).toBe("Version inconnue");
  });

  it("version disponible : montre la page de téléchargement ; échec : le dit sans alarmer", () => {
    mockIPC((cmd) => (cmd === "settings_get" ? defaults : []));
    const page = "https://github.com/Trigenys/tholosvault/releases/tag/v0.2.0";
    const { unmount } = render(
      <Settings
        version="0.1.0"
        update={{ current: "0.1.0", latest: "0.2.0", state: "available", release_url: page }}
        driver={ready}
        driverError={null}
        onCheckDriver={() => undefined}
      />,
    );
    expect(screen.getByRole("status", { name: "Version de l'app" })).toHaveTextContent("version 0.2.0 disponible");
    expect(screen.getByText(page)).toBeInTheDocument();
    unmount();

    render(
      <Settings
        version="0.1.0"
        updateError="impossible de joindre GitHub pour chercher les mises à jour : vérifiez la connexion à Internet"
        driver={ready}
        driverError={null}
        onCheckDriver={() => undefined}
      />,
    );
    expect(screen.getByRole("status", { name: "Version de l'app" })).toHaveTextContent(/^Version 0\.1\.0$/);
    expect(screen.getByText(/Mises à jour : impossible de joindre GitHub/)).not.toHaveAttribute("role", "alert");
  });

  it("affiche le refus du cœur si les réglages ne peuvent être enregistrés", async () => {
    setup({
      settings_update: () => {
        throw "réglages illisibles : renommez le fichier";
      },
    });
    const box = await screen.findByRole("checkbox", { name: /statistiques anonymes/ });
    await vi.waitFor(() => expect(box).toBeEnabled());
    fireEvent.click(box);
    expect(await screen.findByRole("alert")).toHaveTextContent("réglages illisibles");
    expect(box).not.toBeChecked();
  });

  it("montre l'historique du jour seulement, en phrases simples, du plus ancien au plus récent", async () => {
    setup();
    const list = await screen.findByRole("list", { name: "Historique d'aujourd'hui" });
    const lines = within(list).getAllByRole("listitem");
    expect(lines.map((li) => li.textContent)).toEqual([
      "00:02 jeux.vault · Ouverte comme un lecteur, en lecture seule (3 fichiers).",
      "00:05 photos.vault · Réparation : 1 fichier non récupérable.",
    ]);
    expect(lines[1]).toHaveClass("bad-text");
    expect(list).not.toHaveTextContent("Lecteur fermé.");
  });

  it("crée le fichier de diagnostic à l'emplacement choisi et permet de le relire avant envoi", async () => {
    const { calls } = setup();
    fireEvent.click(screen.getByRole("button", { name: "Voir le contenu" }));
    const pre = await screen.findByLabelText("Contenu du fichier de diagnostic");
    expect(pre).toHaveTextContent('"schema": "tholos-desktop-diagnostic/1"');
    fireEvent.click(screen.getByRole("button", { name: "Masquer le contenu" }));
    expect(screen.queryByLabelText("Contenu du fichier de diagnostic")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Créer le fichier" }));
    await screen.findByText(/Fichier enregistré \(2,4 Ko\)/);
    expect(calls.find((c) => c.cmd === "diagnostics_export")?.args).toEqual({
      dest: "/home/ana/tholosvault-diagnostic.json",
    });
  });

  it("propose de saisir le chemin si le dialogue système manque, et affiche une erreur actionnable", async () => {
    setup({
      "plugin:dialog|save": () => {
        throw "dialogue indisponible";
      },
      diagnostics_export: (args) => {
        if (args.dest === "/tmp") throw "« /tmp » est un dossier : choisissez un nom de fichier.";
        return { path: args.dest, bytes: 900 };
      },
    });
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Créer le fichier" })));
    const field = await screen.findByRole("textbox", { name: "Emplacement du fichier de diagnostic" });
    fireEvent.change(field, { target: { value: "/tmp" } });
    fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("est un dossier");
    fireEvent.change(field, { target: { value: "/tmp/diag.json" } });
    fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
    expect(await screen.findByText(/Fichier enregistré \(900 o\)/)).toBeInTheDocument();
  });

  it("explique quoi faire si le composant d'ouverture manque", () => {
    mockIPC((cmd) => {
      if (cmd === "settings_get") return defaults;
      if (cmd === "history_list") return [];
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(
      <Settings
        version={null}
        driver={{ ...ready, state: "missing", install_hint: "Installez fuse3 avec votre gestionnaire de paquets.", install_url: null }}
        driverError={null}
        onCheckDriver={() => {}}
      />,
    );
    expect(screen.getByText("Composant fuse3 à installer")).toBeInTheDocument();
    expect(screen.getByText("Installez fuse3 avec votre gestionnaire de paquets.")).toBeInTheDocument();
  });

  it("isSameDay compare les jours locaux", () => {
    const now = new Date(2026, 11, 15, 14, 0);
    expect(isSameDay(new Date(2026, 11, 15, 0, 1).getTime() / 1000, now)).toBe(true);
    expect(isSameDay(new Date(2026, 11, 14, 23, 59).getTime() / 1000, now)).toBe(false);
  });
});
