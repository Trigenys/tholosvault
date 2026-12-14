import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import { missing, readable } from "../test/fixtures";
import Library from "./Library";

// Libellés de référence : docs/produit/maquette-desktop.md (écran 1 et vocabulaire).
const JARGON = /parité|racine|ratio|monter|lisible|illisible|morceau/i;

describe("Mes archives", () => {
  it("affiche l'état vide et les deux actions de la maquette", async () => {
    mockIPC((cmd) => {
      if (cmd === "library_list") return [];
      throw new Error(`commande inattendue : ${cmd}`);
    });
    const onCreate = vi.fn();
    render(<Library onOpen={() => {}} onCreate={onCreate} onMount={() => {}} />);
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
    render(<Library onOpen={onOpen} onCreate={() => {}} onMount={onMount} />);

    const table = await screen.findByRole("table");
    const headers = within(table).getAllByRole("columnheader").map((h) => h.textContent);
    expect(headers.slice(0, 5)).toEqual(["Nom", "État", "Taille", "Place gagnée", "Dernier contrôle"]);
    expect(table.textContent).not.toMatch(JARGON);

    const row = screen.getByRole("button", { name: "jeux.vault" }).closest("tr")!;
    expect(within(row).getByText("Prête")).toBeInTheDocument();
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
      if (cmd === "plugin:dialog|open") throw "sélecteur indisponible";
      if (cmd === "library_add") {
        expect((args as { path: string }).path).toBe("/archives/jeux.vault");
        return readable;
      }
      throw new Error(`commande inattendue : ${cmd}`);
    });
    const onOpen = vi.fn();
    render(<Library onOpen={onOpen} onCreate={() => {}} onMount={() => {}} />);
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
    render(<Library onOpen={() => {}} onCreate={() => {}} onMount={() => {}} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("bibliothèque illisible");
  });
});
