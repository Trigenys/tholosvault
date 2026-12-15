import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import type { LastCheck, LibraryItem } from "../lib/api";
import { missing, readable } from "../test/fixtures";
import Library from "./Library";

// Libellés de référence : docs/produit/maquette-desktop.md (écran 1 et vocabulaire).
const JARGON = /parité|racine|ratio|monter|lisible|illisible|morceau/i;

describe("Mes archives", () => {
  it("affiche l'état vide et les deux actions de la maquette", async () => {
    mockIPC((cmd) => {
      if (cmd === "library_list") return [];
      if (cmd === "mounts_list") return [];
      throw new Error(`commande inattendue : ${cmd}`);
    });
    const onCreate = vi.fn();
    render(<Library onOpen={() => {}} onCreate={onCreate} onMount={() => {}} onRepair={() => {}} />);
    expect(screen.getByRole("heading", { name: "Mes archives" })).toBeInTheDocument();
    expect(await screen.findByText("Vous n'avez encore aucune archive.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Ajouter une archive existante" })).toBeEnabled();
    fireEvent.click(screen.getByRole("button", { name: "Nouvelle archive" }));
    expect(onCreate).toHaveBeenCalled();
  });

  it("liste les archives en langage simple, avec recherche et retrait", async () => {
    let library = [readable, missing];
    const removed: string[] = [];
    mockIPC((cmd, args) => {
      if (cmd === "library_list") return library;
      if (cmd === "mounts_list") return [];
      if (cmd === "library_remove") {
        const path = (args as { path: string }).path;
        removed.push(path);
        library = library.filter((i) => i.path !== path);
        return null;
      }
      throw new Error(`commande inattendue : ${cmd}`);
    });
    const onOpen = vi.fn();
    const onMount = vi.fn();
    render(<Library onOpen={onOpen} onCreate={() => {}} onMount={onMount} onRepair={() => {}} />);

    const table = await screen.findByRole("table");
    const headers = within(table).getAllByRole("columnheader").map((h) => h.textContent);
    expect(headers.slice(0, 5)).toEqual(["Nom", "État", "Taille", "Place gagnée", "Dernier contrôle"]);
    expect(table.textContent).not.toMatch(JARGON);

    const row = screen.getByRole("button", { name: "jeux.vault" }).closest("tr")!;
    expect(within(row).getByText("À contrôler")).toBeInTheDocument();
    expect(row).toHaveTextContent("pas encore contrôlée");
    expect(row).toHaveTextContent("1,1 Mo au lieu de 4,8 Mo");
    expect(within(row).getByText("77 %")).toBeInTheDocument();

    const bad = screen.getByText("photos.vault").closest("tr")!;
    expect(within(bad).getByText("Ne s'ouvre plus")).toHaveAttribute("title", missing.error);

    fireEvent.click(screen.getByRole("button", { name: "jeux.vault" }));
    expect(onOpen).toHaveBeenCalledWith(readable.path);
    fireEvent.click(within(row).getByRole("button", { name: "Ouvrir" }));
    expect(onMount).toHaveBeenCalledWith(readable.path);

    fireEvent.change(screen.getByRole("searchbox", { name: "Rechercher une archive" }), {
      target: { value: "photo" },
    });
    expect(screen.queryByRole("button", { name: "jeux.vault" })).not.toBeInTheDocument();

    fireEvent.click(within(bad).getByRole("button", { name: "Retirer de la liste" }));
    await screen.findByText("Aucune archive ne correspond à « photo ».");
    expect(removed).toEqual([missing.path]);
  });

  it("propose de coller le chemin si le sélecteur système manque, puis ouvre l'archive", async () => {
    mockIPC((cmd, args) => {
      if (cmd === "library_list") return [];
      if (cmd === "mounts_list") return [];
      if (cmd === "plugin:dialog|open") throw "sélecteur indisponible";
      if (cmd === "library_add") {
        expect((args as { path: string }).path).toBe("/archives/jeux.vault");
        return readable;
      }
      throw new Error(`commande inattendue : ${cmd}`);
    });
    const onOpen = vi.fn();
    render(<Library onOpen={onOpen} onCreate={() => {}} onMount={() => {}} onRepair={() => {}} />);
    await screen.findByText("Vous n'avez encore aucune archive.");
    fireEvent.click(screen.getByRole("button", { name: "Ajouter une archive existante" }));
    const field = await screen.findByRole("textbox", { name: "Chemin d'une archive" });
    fireEvent.change(field, { target: { value: " /archives/jeux.vault " } });
    fireEvent.click(screen.getByRole("button", { name: "Ajouter" }));
    await vi.waitFor(() => expect(onOpen).toHaveBeenCalledWith(readable.path));
  });

  it("affiche l'erreur du cœur si la liste des archives est illisible", async () => {
    mockIPC(() => {
      throw "bibliothèque illisible : renommez ce fichier";
    });
    render(<Library onOpen={() => {}} onCreate={() => {}} onMount={() => {}} onRepair={() => {}} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("bibliothèque illisible");
  });

  it("affiche l'état, le dernier contrôle et l'action de chaque ligne (maquette, écran 1)", async () => {
    const now = Math.floor(Date.now() / 1000);
    const check = (over: Partial<LastCheck>): LastCheck => ({
      at: now - 2 * 3600,
      source: "full_check",
      healthy: true,
      repairable: true,
      damaged_chunks: 0,
      affected_files: 0,
      file_len: 1,
      file_modified_ms: 1,
      ...over,
    });
    const item = (name: string, over: Partial<LibraryItem>): LibraryItem => ({
      ...readable,
      path: `/archives/${name}`,
      name,
      ...over,
    });
    const library = [
      item("jeux.vault", { status: "healthy", last_check: check({}) }),
      item("sources.vault", { status: "healthy", last_check: check({ at: now - 86_400 - 60 }) }),
      item("photos.vault", {
        status: "needs_repair",
        last_check: check({ at: now - 300, healthy: false, damaged_chunks: 4, affected_files: 3 }),
      }),
      item("clients.vault", { status: "unchecked", stale: true, last_check: check({ at: now - 12 * 86_400 }) }),
    ];
    let mounted = [
      { path: "/archives/jeux.vault", mountpoint: "E:", read_only: true, backend: "winfsp", files: 3, bytes: 1, mounted_at: now },
    ];
    const closed: string[] = [];
    mockIPC((cmd, args) => {
      if (cmd === "library_list") return library;
      if (cmd === "mounts_list") return mounted;
      if (cmd === "archive_unmount") {
        const path = (args as { path: string }).path;
        closed.push(path);
        mounted = [];
        return { path, mountpoint: "E:", removed_mountpoint: false, message: "fermée" };
      }
      throw new Error(`commande inattendue : ${cmd}`);
    });
    const onRepair = vi.fn();
    const onMount = vi.fn();
    render(<Library onOpen={() => {}} onCreate={() => {}} onMount={onMount} onRepair={onRepair} />);

    const rowOf = async (name: string) => (await screen.findByRole("button", { name })).closest("tr")!;

    const games = await rowOf("jeux.vault");
    expect(await within(games).findByText("Ouverte sur E:")).toBeInTheDocument();
    expect(games).toHaveTextContent("il y a 2 h · tout va bien");

    const sources = await rowOf("sources.vault");
    expect(within(sources).getByText("En bon état")).toBeInTheDocument();
    expect(sources).toHaveTextContent("hier · tout va bien");
    fireEvent.click(within(sources).getByRole("button", { name: "Ouvrir" }));
    expect(onMount).toHaveBeenCalledWith("/archives/sources.vault");

    const photos = await rowOf("photos.vault");
    expect(photos).toHaveClass("row-bad");
    expect(within(photos).getByText("À réparer")).toBeInTheDocument();
    expect(photos).toHaveTextContent("il y a 5 min · 3 fichiers abîmés");
    fireEvent.click(within(photos).getByRole("button", { name: "Réparer" }));
    expect(onRepair).toHaveBeenCalledWith("/archives/photos.vault");

    const clients = await rowOf("clients.vault");
    expect(within(clients).getByText("À contrôler")).toBeInTheDocument();
    expect(clients).toHaveTextContent("il y a 12 jours · modifiée depuis, à contrôler");

    // Bandeau de la maquette pour l'archive à réparer.
    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent(
      "photos.vault est légèrement endommagée. Pas d'inquiétude : elle contient de quoi se réparer elle-même.",
    );
    fireEvent.click(within(alert).getByRole("button", { name: "Réparer" }));
    expect(onRepair).toHaveBeenCalledTimes(2);

    expect(screen.getByRole("table").textContent).not.toMatch(JARGON);

    fireEvent.click(within(games).getByRole("button", { name: "Fermer" }));
    await vi.waitFor(() => expect(closed).toEqual(["/archives/jeux.vault"]));
    expect(await within(games).findByText("En bon état")).toBeInTheDocument();
    expect(within(games).getByRole("button", { name: "Ouvrir" })).toBeInTheDocument();
  });

  it("annonce une archive abîmée au-delà de sa réserve de secours", async () => {
    const lost: LibraryItem = {
      ...readable,
      status: "needs_repair",
      last_check: {
        at: Math.floor(Date.now() / 1000),
        source: "repair",
        healthy: false,
        repairable: false,
        damaged_chunks: 1,
        affected_files: 0,
        file_len: 1,
        file_modified_ms: 1,
      },
    };
    mockIPC((cmd) => {
      if (cmd === "library_list") return [lost];
      if (cmd === "mounts_list") throw "lecteurs indisponibles";
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<Library onOpen={() => {}} onCreate={() => {}} onMount={() => {}} onRepair={() => {}} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("endommagée au-delà de sa réserve de secours");
    const row = screen.getByRole("button", { name: "jeux.vault" }).closest("tr")!;
    expect(row).toHaveTextContent("à l'instant · 1 partie abîmée");
  });

  it("sous Linux et macOS, montre « Ouverte comme lecteur » et le dossier en infobulle", async () => {
    mockIPC((cmd) => {
      if (cmd === "library_list") return [{ ...readable, status: "healthy" }];
      if (cmd === "mounts_list") {
        return [
          { path: readable.path, mountpoint: "/home/ana/lecteurs/jeux", read_only: true, backend: "fuse3", files: 3, bytes: 1, mounted_at: 0 },
        ];
      }
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<Library onOpen={() => {}} onCreate={() => {}} onMount={() => {}} onRepair={() => {}} />);
    expect(await screen.findByText("Ouverte comme lecteur")).toHaveAttribute("title", "/home/ana/lecteurs/jeux");
  });
});
