import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import { missing, readable } from "../test/fixtures";
import Library from "./Library";

describe("Bibliothèque", () => {
  it("affiche l'état vide et le bouton Ouvrir", async () => {
    mockIPC((cmd) => {
      if (cmd === "library_list") return [];
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<Library onOpen={() => {}} />);
    expect(await screen.findByText("Aucune archive dans la bibliothèque.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Ouvrir une archive…" })).toBeEnabled();
  });

  it("liste les archives avec chiffres, statut, recherche et retrait", async () => {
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
    render(<Library onOpen={onOpen} />);

    const row = (await screen.findByText("jeux.vault")).closest("tr")!;
    expect(within(row).getByText("Lisible")).toBeInTheDocument();
    expect(within(row).getByText("2,0 Mio")).toBeInTheDocument();
    expect(within(row).getByText("2,35×")).toBeInTheDocument();
    expect(within(row).getByText("ab12cd34ef56…")).toBeInTheDocument();

    const bad = screen.getByText("photos.vault").closest("tr")!;
    expect(within(bad).getByText("Illisible")).toHaveAttribute("title", missing.error);
    expect(within(bad).getByRole("button", { name: "Détail" })).toBeDisabled();

    fireEvent.click(within(row).getByRole("button", { name: "Détail" }));
    expect(onOpen).toHaveBeenCalledWith(readable.path);

    fireEvent.change(screen.getByRole("searchbox", { name: "Rechercher une archive" }), {
      target: { value: "photo" },
    });
    expect(screen.queryByText("jeux.vault")).not.toBeInTheDocument();

    fireEvent.click(within(screen.getByText("photos.vault").closest("tr")!).getByRole("button", { name: "Retirer" }));
    await screen.findByText("Aucune archive ne correspond à « photo ».");
    expect(removed).toEqual([missing.path]);
  });

  it("ajoute une archive par son chemin et ouvre son détail", async () => {
    mockIPC((cmd, args) => {
      if (cmd === "library_list") return [];
      if (cmd === "library_add") {
        expect((args as { path: string }).path).toBe("/archives/jeux.vault");
        return readable;
      }
      throw new Error(`commande inattendue : ${cmd}`);
    });
    const onOpen = vi.fn();
    render(<Library onOpen={onOpen} />);
    await screen.findByText("Aucune archive dans la bibliothèque.");
    fireEvent.change(screen.getByRole("textbox", { name: "Chemin d'une archive" }), {
      target: { value: " /archives/jeux.vault " },
    });
    fireEvent.click(screen.getByRole("button", { name: "Ajouter" }));
    await vi.waitFor(() => expect(onOpen).toHaveBeenCalledWith(readable.path));
  });

  it("affiche l'erreur du cœur si la bibliothèque est illisible", async () => {
    mockIPC(() => {
      throw "bibliothèque illisible : renommez ce fichier";
    });
    render(<Library onOpen={() => {}} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("bibliothèque illisible");
  });
});
