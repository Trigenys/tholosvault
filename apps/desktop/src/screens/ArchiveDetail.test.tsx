import { fireEvent, render, screen } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it } from "vitest";
import { entries, overview } from "../test/fixtures";
import ArchiveDetail from "./ArchiveDetail";

describe("Détail d'une archive", () => {
  it("affiche le bilan, la racine et l'arborescence navigable", async () => {
    mockIPC((cmd, args) => {
      expect((args as { path: string }).path).toBe("/archives/jeux.vault");
      if (cmd === "archive_overview") return overview;
      if (cmd === "list_entries") return entries;
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<ArchiveDetail path="/archives/jeux.vault" onBack={() => {}} />);

    expect(screen.getByRole("heading", { name: "jeux.vault" })).toBeInTheDocument();
    expect(await screen.findByText(overview.archive_root)).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Contenu" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("tab", { name: "Intégrité" })).toBeDisabled();

    const tree = await screen.findByRole("tree", { name: "Arborescence de l'archive" });
    expect(tree).toHaveTextContent("readme.txt");
    // Premier niveau ouvert, sous-dossiers repliés.
    expect(screen.queryByText("data.bin")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /slot1\// }));
    expect(screen.getByText("data.bin")).toBeInTheDocument();
  });

  it("affiche un message actionnable si l'archive ne s'ouvre pas", async () => {
    mockIPC(() => {
      throw "impossible d'ouvrir « x.vault » : … lancez « tholos verify »";
    });
    render(<ArchiveDetail path="x.vault" onBack={() => {}} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("tholos verify");
  });
});
