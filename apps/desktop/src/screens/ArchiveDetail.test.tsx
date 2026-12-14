import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import { entries, overview } from "../test/fixtures";
import ArchiveDetail from "./ArchiveDetail";

describe("Contenu d'une archive", () => {
  it("affiche le bilan simple, les actions de la maquette et les dossiers navigables", async () => {
    mockIPC((cmd, args) => {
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
    expect(screen.getByRole("button", { name: "Extraire…" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "Ouvrir comme lecteur" }));
    expect(onMount).toHaveBeenCalledWith("/archives/jeux.vault");
    fireEvent.click(screen.getByRole("button", { name: "Contrôler" }));
    expect(onCheck).toHaveBeenCalledWith("/archives/jeux.vault");
    expect(screen.getByRole("tab", { name: "Contenu" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("tab", { name: "État de santé" })).toBeDisabled();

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
});
