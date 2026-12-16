import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import type { LibraryItem } from "../lib/api";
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
    expect(screen.getByRole("button", { name: "Extraire…" })).toBeDisabled();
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
