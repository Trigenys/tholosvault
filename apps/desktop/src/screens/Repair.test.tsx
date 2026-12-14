import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import type { RepairOutcome } from "../lib/api";
import Repair from "./Repair";

// Libellés de référence : docs/produit/maquette-desktop.md (écran 6 et vocabulaire).
const JARGON = /parité|merkle|chunk|shard|reed|solomon/i;

const partial: RepairOutcome = {
  status: "unrepairable",
  damaged_chunks: [1, 2, 7],
  repaired_files: ["photos/IMG_1180.CR2", "VID_0032.MP4"],
  unrecoverable_files: ["photos/IMG_4412.CR2"],
  patched_shards: 3,
  trailer_copies_restored: 0,
  healthy_after: false,
  backup_path: "/archives/jeux.avant-reparation.vault",
  message: "Réparation partielle : 1 fichier(s) restent non récupérables ; restaurez-les depuis une autre copie de l'archive.",
};

function setup(answer: (req: { path: string; backup: boolean }) => unknown) {
  const requests: { path: string; backup: boolean }[] = [];
  mockIPC((cmd, args) => {
    if (cmd === "archive_repair") {
      const req = (args as { request: { path: string; backup: boolean } }).request;
      requests.push(req);
      return answer(req);
    }
    throw new Error(`commande inattendue : ${cmd}`);
  });
  const props = { onBack: vi.fn(), onCheckAgain: vi.fn(), onLibrary: vi.fn() };
  render(<Repair path="/archives/jeux.vault" {...props} />);
  return { requests, ...props };
}

describe("Réparer", () => {
  it("répare par la réserve de secours après une copie de sécurité, puis donne le bilan fichier par fichier", async () => {
    let finish: (o: RepairOutcome) => void = () => {};
    const { requests, onCheckAgain, onLibrary, onBack } = setup(
      () => new Promise<RepairOutcome>((resolve) => (finish = resolve)),
    );
    expect(screen.getByRole("heading", { name: "Réparer jeux.vault" })).toBeInTheDocument();
    const source = screen.getByLabelText("Réparer avec");
    expect(source).toHaveValue("reserve");
    expect(within(source).getByRole("option", { name: "une autre copie de l'archive…" })).toBeDisabled();
    expect(screen.getByText(/Une copie de sécurité de l'archive est faite avant/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Réparer maintenant" }));
    expect(await screen.findByRole("status")).toHaveTextContent("Réparation en cours");
    expect(requests).toEqual([{ path: "/archives/jeux.vault", backup: true }]);
    expect(screen.queryByRole("button", { name: "Réparer maintenant" })).not.toBeInTheDocument();

    await act(async () => finish(partial));
    expect(screen.getByRole("status")).toHaveTextContent(/Réparation terminée en .+\./);
    expect(screen.getByRole("status")).toHaveTextContent("Une copie de sécurité a été faite avant, au cas où.");
    expect(screen.getByText("Fichiers réparés", { selector: ".label" }).nextSibling).toHaveTextContent("2");
    expect(screen.getByText("Non récupérable", { selector: ".label" }).nextSibling).toHaveTextContent("1");
    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("IMG_4412.CR2 n'a pas pu être réparé");
    expect(alert).toHaveTextContent("Tous les autres fichiers sont intacts.");

    const rows = within(screen.getByRole("table")).getAllByRole("row").map((r) => r.textContent);
    expect(rows).toEqual([
      "FichierProblèmeRésultat",
      "IMG_1180.CR2abîméRéparé ✓",
      "VID_0032.MP4abîméRéparé ✓",
      "IMG_4412.CR2abîméNon récupérable",
    ]);

    fireEvent.click(screen.getByRole("button", { name: "Contrôler à nouveau" }));
    expect(onCheckAgain).toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Retour à mes archives" }));
    expect(onLibrary).toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "← Contrôle de jeux.vault" }));
    expect(onBack).toHaveBeenCalled();

    const tech = screen.getByText("Détails techniques").closest("details")!;
    expect(tech).toHaveTextContent("/archives/jeux.avant-reparation.vault");
    tech.remove();
    expect(document.body.textContent).not.toMatch(JARGON);
  });

  it("archive trop abîmée : rien n'est écrit, le message du cœur s'affiche en alerte", async () => {
    setup(() => ({
      ...partial,
      repaired_files: [],
      unrecoverable_files: ["a.bin", "b.bin"],
      patched_shards: 0,
      backup_path: null,
      message: "La réserve de secours ne suffit pas : 5 blocs abîmés au même endroit pour 2 reconstructibles. Rien n'a été modifié.",
    }));
    fireEvent.click(screen.getByRole("button", { name: "Réparer maintenant" }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Rien n'a été modifié.");
    expect(screen.queryByText(/Réparation terminée/)).not.toBeInTheDocument();
    expect(screen.getByText("Non récupérable", { selector: ".label" }).nextSibling).toHaveTextContent("2");
  });

  it("rien à réparer : message simple, sans bilan chiffré", async () => {
    setup(() => ({
      ...partial,
      status: "nothing_to_do",
      damaged_chunks: [],
      repaired_files: [],
      unrecoverable_files: [],
      patched_shards: 0,
      healthy_after: true,
      backup_path: null,
      message: "Archive en bon état : rien à réparer.",
    }));
    fireEvent.click(screen.getByRole("button", { name: "Réparer maintenant" }));
    expect(await screen.findByText("Archive en bon état : rien à réparer.")).toBeInTheDocument();
    expect(screen.queryByText("Fichiers réparés")).not.toBeInTheDocument();
    expect(screen.queryByRole("table")).not.toBeInTheDocument();
  });

  it("une erreur d'écriture s'affiche et la réparation peut être relancée", async () => {
    let calls = 0;
    setup(() => {
      calls += 1;
      throw "la réparation a échoué : disque plein. L'archive d'origine n'a pas été remplacée ; vérifiez la place disponible et les droits d'écriture, puis réessayez.";
    });
    fireEvent.click(screen.getByRole("button", { name: "Réparer maintenant" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("n'a pas été remplacée");
    fireEvent.click(screen.getByRole("button", { name: "Réessayer" }));
    await vi.waitFor(() => expect(calls).toBe(2));
  });
});
