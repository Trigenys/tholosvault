import { act, fireEvent, render, screen, within } from "@testing-library/react";
import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import type { ExtractEvent, ExtractReport, LibraryItem } from "../lib/api";
import { entries, overview, readable } from "../test/fixtures";
import ArchiveDetail from "./ArchiveDetail";

describe("Contenu d'une archive", () => {
  it("affiche le bilan simple, les actions de la maquette et les dossiers navigables", async () => {
    const yesterday = Date.now() / 1000 - 86_400 - 60;
    const healthy: LibraryItem = {
      ...readable,
      status: "healthy",
      last_check: {
        at: yesterday,
        source: "full_check",
        healthy: true,
        repairable: true,
        damaged_chunks: 0,
        affected_files: 0,
        file_len: 1,
        file_modified_ms: 1,
      },
    };
    mockIPC((cmd, args) => {
      if (cmd === "library_list") return [healthy];
      expect((args as { path: string }).path).toBe("/archives/jeux.vault");
      if (cmd === "archive_overview") return overview;
      if (cmd === "list_entries") return entries;
      throw new Error(`commande inattendue : ${cmd}`);
    });
    const onCheck = vi.fn();
    const onMount = vi.fn();
    render(<ArchiveDetail path="/archives/jeux.vault" onBack={() => {}} onCheck={onCheck} onMount={onMount} />);

    expect(screen.getByRole("heading", { name: "jeux.vault" })).toBeInTheDocument();
    expect(await screen.findByText("Peut se réparer seule")).toBeInTheDocument();
    expect(screen.getByText("77 %")).toBeInTheDocument();
    // Maquette : état et dernier contrôle rangés par le cœur.
    expect(await screen.findByText("En bon état")).toBeInTheDocument();
    expect(screen.getByText("Hier · tout va bien")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Extraire…" })).toBeEnabled();
    fireEvent.click(screen.getByRole("button", { name: "Ouvrir comme lecteur" }));
    expect(onMount).toHaveBeenCalledWith("/archives/jeux.vault");
    fireEvent.click(screen.getByRole("button", { name: "Contrôler" }));
    expect(onCheck).toHaveBeenCalledWith("/archives/jeux.vault");
    expect(screen.getByRole("tab", { name: "Contenu" })).toHaveAttribute("aria-selected", "true");
    // Maquette : l'onglet « État de santé » mène à l'écran 5.
    onCheck.mockClear();
    fireEvent.click(screen.getByRole("tab", { name: "État de santé" }));
    expect(onCheck).toHaveBeenCalledWith("/archives/jeux.vault");

    // Les termes techniques restent dans les détails repliés.
    const tech = screen.getByText("Détails techniques").closest("details")!;
    expect(tech).not.toHaveAttribute("open");
    expect(within(tech).getByText(new RegExp(overview.archive_root))).toBeInTheDocument();

    // Premier niveau : dossier puis fichier ; on entre dans un dossier, puis on remonte.
    const table = await screen.findByRole("table");
    expect(table).toHaveTextContent("readme.txt");
    expect(screen.queryByText("data.bin")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Dossier saves" }));
    fireEvent.click(screen.getByRole("button", { name: "Dossier slot1" }));
    expect(screen.getByText("data.bin")).toBeInTheDocument();
    const crumbs = screen.getByRole("navigation", { name: "Dossier affiché" });
    fireEvent.click(within(crumbs).getByRole("button", { name: "jeux.vault" }));
    expect(screen.getByText("readme.txt")).toBeInTheDocument();
  });

  it("affiche un message actionnable si l'archive ne s'ouvre pas", async () => {
    mockIPC(() => {
      throw "impossible d'ouvrir « x.vault » : … lancez « tholos verify »";
    });
    render(<ArchiveDetail path="x.vault" onBack={() => {}} onCheck={() => {}} onMount={() => {}} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("impossible d'ouvrir");
    expect(screen.getByRole("button", { name: "Contrôler" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Ouvrir comme lecteur" })).toBeDisabled();
  });

  it("archive à réparer : pastille et phrase du dernier contrôle", async () => {
    const damaged: LibraryItem = {
      ...readable,
      status: "needs_repair",
      last_check: {
        at: Date.now() / 1000 - 2 * 3600 - 60,
        source: "full_check",
        healthy: false,
        repairable: true,
        damaged_chunks: 4,
        affected_files: 2,
        file_len: 1,
        file_modified_ms: 1,
      },
    };
    mockIPC((cmd) => {
      if (cmd === "library_list") return [damaged];
      if (cmd === "archive_overview") return overview;
      if (cmd === "list_entries") return entries;
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<ArchiveDetail path="/archives/jeux.vault" onBack={() => {}} onCheck={() => {}} onMount={() => {}} />);
    expect(await screen.findByText("À réparer")).toBeInTheDocument();
    expect(screen.getByText("Il y a 2 h · 2 fichiers abîmés")).toBeInTheDocument();
  });

  it("archive hors bibliothèque ou bibliothèque illisible : pas de pastille, pas encore contrôlée", async () => {
    mockIPC((cmd) => {
      if (cmd === "library_list") throw "bibliothèque illisible";
      if (cmd === "archive_overview") return overview;
      if (cmd === "list_entries") return entries;
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<ArchiveDetail path="/archives/jeux.vault" onBack={() => {}} onCheck={() => {}} onMount={() => {}} />);
    expect(await screen.findByText("Pas encore contrôlée")).toBeInTheDocument();
    expect(screen.queryByText(/En bon état|À réparer|À contrôler/)).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});

interface PendingExtract {
  dest: string;
  selection: string[];
  emit: (e: ExtractEvent) => void;
  resolve: (r: ExtractReport | null) => void;
}

function setupExtract(folderPicked: string | null = "/home/ana/sortie") {
  const runs: PendingExtract[] = [];
  const cancels: string[] = [];
  mockIPC((cmd, args) => {
    const a = args as { path: string; dest: string; selection: string[]; onEvent: Channel<ExtractEvent> };
    if (cmd === "library_list") return [readable];
    if (cmd === "archive_overview") return overview;
    if (cmd === "list_entries") return entries;
    if (cmd === "plugin:dialog|open") return folderPicked;
    if (cmd === "archive_extract_cancel") {
      cancels.push(a.path);
      return true;
    }
    if (cmd === "archive_extract") {
      expect(a.path).toBe("/archives/jeux.vault");
      return new Promise((resolve) => {
        runs.push({ dest: a.dest, selection: a.selection, emit: (e) => a.onEvent.onmessage(e), resolve });
      });
    }
    throw new Error(`commande inattendue : ${cmd}`);
  });
  const onCheck = vi.fn();
  render(<ArchiveDetail path="/archives/jeux.vault" onBack={() => {}} onCheck={onCheck} onMount={() => {}} />);
  return { runs, cancels, onCheck };
}

const okReport: ExtractReport = {
  dest: "/home/ana/sortie",
  files_total: 3,
  extracted: 2,
  up_to_date: 1,
  failed: [],
  bytes_written: 300_020,
  elapsed_ms: 40,
  ok: true,
  message: "2 fichiers extraits (300 ko), 1 fichier déjà à jour.",
};

describe("Extraire…", () => {
  it("demande le dossier, montre la progression puis le bilan", async () => {
    const { runs } = setupExtract();
    await screen.findByRole("table");
    fireEvent.click(screen.getByRole("button", { name: "Extraire…" }));
    await vi.waitFor(() => expect(runs.length).toBe(1));
    expect(runs[0].dest).toBe("/home/ana/sortie");
    expect(runs[0].selection).toEqual([]);
    expect(screen.getByRole("button", { name: "Extraire…" })).toBeDisabled();

    act(() => {
      runs[0].emit({ event: "started", files_total: 3, bytes_total: 600_020 });
      runs[0].emit({
        event: "progress",
        files_done: 1,
        files_total: 3,
        bytes_done: 300_010,
        bytes_total: 600_020,
        current: "saves/copie.bin",
      });
    });
    const panel = screen.getByRole("region", { name: "Extraction en cours" });
    expect(panel).toHaveTextContent("Extraction de « jeux.vault » en cours");
    expect(panel).toHaveTextContent("1 fichier sur 3");
    expect(within(panel).getByRole("progressbar", { name: "Extraction" })).toHaveAttribute("aria-valuenow", "50");
    expect(panel).toHaveTextContent("saves/copie.bin");

    await act(async () => runs[0].resolve(okReport));
    expect(screen.queryByRole("region", { name: "Extraction en cours" })).not.toBeInTheDocument();
    const status = screen.getByRole("status");
    expect(status).toHaveTextContent("2 fichiers extraits (300 ko), 1 fichier déjà à jour.");
    expect(status).toHaveTextContent("/home/ana/sortie");
    expect(screen.getByRole("button", { name: "Extraire…" })).toBeEnabled();
  });

  it("extrait seulement le dossier affiché", async () => {
    const { runs } = setupExtract();
    await screen.findByRole("table");
    fireEvent.click(screen.getByRole("button", { name: "Dossier saves" }));
    fireEvent.click(screen.getByRole("button", { name: "Dossier slot1" }));
    fireEvent.click(screen.getByRole("button", { name: "Extraire…" }));
    await vi.waitFor(() => expect(runs.length).toBe(1));
    expect(runs[0].selection).toEqual(["saves/slot1"]);
    expect(screen.getByRole("region", { name: "Extraction en cours" })).toHaveTextContent(
      "Extraction de « slot1 » en cours",
    );
  });

  it("ne lance rien si la personne ferme le sélecteur", async () => {
    const { runs } = setupExtract(null);
    await screen.findByRole("table");
    fireEvent.click(screen.getByRole("button", { name: "Extraire…" }));
    await act(async () => {});
    expect(runs.length).toBe(0);
    expect(screen.queryByRole("region", { name: "Extraction en cours" })).not.toBeInTheDocument();
  });

  it("« Arrêter » demande l'arrêt puis rassure sur les fichiers déjà en place", async () => {
    const { runs, cancels } = setupExtract();
    await screen.findByRole("table");
    fireEvent.click(screen.getByRole("button", { name: "Extraire…" }));
    await vi.waitFor(() => expect(runs.length).toBe(1));
    fireEvent.click(screen.getByRole("button", { name: "Arrêter" }));
    await vi.waitFor(() => expect(cancels).toEqual(["/archives/jeux.vault"]));
    expect(screen.getByRole("button", { name: "Arrêt demandé…" })).toBeDisabled();
    await act(async () => runs[0].resolve(null));
    expect(screen.getByRole("status")).toHaveTextContent(
      "Extraction arrêtée : les fichiers déjà terminés sont complets",
    );
  });

  it("fichier abîmé : liste les fichiers non extraits et mène au contrôle", async () => {
    const { runs, onCheck } = setupExtract();
    await screen.findByRole("table");
    fireEvent.click(screen.getByRole("button", { name: "Extraire…" }));
    await vi.waitFor(() => expect(runs.length).toBe(1));
    await act(async () =>
      runs[0].resolve({
        ...okReport,
        extracted: 1,
        failed: [{ path: "saves/slot1/data.bin", reason: "une partie de ce fichier est abîmée dans l'archive" }],
        ok: false,
        message: "1 fichier extrait (20 octets), 1 fichier déjà à jour. 1 fichier non extrait : lancez « Contrôler » puis « Réparer ».",
      }),
    );
    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("1 fichier non extrait");
    expect(alert).toHaveTextContent("saves/slot1/data.bin : une partie de ce fichier est abîmée");
    fireEvent.click(within(alert).getByRole("button", { name: "Contrôler l'archive" }));
    expect(onCheck).toHaveBeenCalledWith("/archives/jeux.vault");
  });

  it("refus du cœur : message actionnable", async () => {
    mockIPC((cmd) => {
      if (cmd === "library_list") return [readable];
      if (cmd === "archive_overview") return overview;
      if (cmd === "list_entries") return entries;
      if (cmd === "plugin:dialog|open") return "/home/ana/un-fichier";
      if (cmd === "archive_extract") throw "« /home/ana/un-fichier » est un fichier : choisissez un dossier où extraire.";
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<ArchiveDetail path="/archives/jeux.vault" onBack={() => {}} onCheck={() => {}} onMount={() => {}} />);
    await screen.findByRole("table");
    fireEvent.click(screen.getByRole("button", { name: "Extraire…" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("choisissez un dossier où extraire");
  });
});
