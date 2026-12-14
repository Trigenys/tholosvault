import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import type { Channel } from "@tauri-apps/api/core";
import { describe, expect, it, vi } from "vitest";
import type { CheckEvent, CheckReport } from "../lib/api";
import { overview } from "../test/fixtures";
import Check from "./Check";

// Libellés de référence : docs/produit/maquette-desktop.md (écran 5 et vocabulaire).
const JARGON = /parité|merkle|chunk|shard|crc|verify/i;

const damagedReport: CheckReport = {
  mode: "full",
  escalated: false,
  chunk_count: 4,
  chunks_checked: 4,
  damaged_chunks: [2],
  affected_files: ["saves/slot1/data.bin"],
  archive_root_ok: false,
  healthy: false,
  repairable: true,
  has_parity: true,
  damaged_parity_shards: 0,
  damaged_trailer_copies: 0,
  elapsed_ms: 192_000,
  message: "1 partie(s) abîmée(s), 1 fichier(s) touché(s). La réserve de secours suffit : lancez « Réparer ».",
};

const healthyReport: CheckReport = {
  ...damagedReport,
  mode: "quick",
  chunks_checked: 2,
  damaged_chunks: [],
  affected_files: [],
  archive_root_ok: true,
  healthy: true,
  elapsed_ms: 400,
  message: "Archive en bon état (contrôle rapide). Le contrôle complet relit toutes les parties.",
};

interface Pending {
  mode: string;
  emit: (e: CheckEvent) => void;
  resolve: (r: CheckReport | null) => void;
}

function setup(onRepair?: () => void) {
  const runs: Pending[] = [];
  const cancels: string[] = [];
  mockIPC((cmd, args) => {
    const a = args as { path: string; mode: string; onEvent: Channel<CheckEvent> };
    if (cmd === "archive_overview") return overview;
    if (cmd === "archive_check_cancel") {
      cancels.push(a.path);
      return true;
    }
    if (cmd === "archive_check") {
      expect(a.path).toBe("/archives/jeux.vault");
      return new Promise((resolve) => {
        runs.push({ mode: a.mode, emit: (e) => a.onEvent.onmessage(e), resolve });
      });
    }
    throw new Error(`commande inattendue : ${cmd}`);
  });
  const onBack = vi.fn();
  const view = render(<Check path="/archives/jeux.vault" onBack={onBack} onRepair={onRepair} />);
  return { runs, cancels, onBack, view };
}

async function firstRun(runs: Pending[]) {
  await vi.waitFor(() => expect(runs.length).toBeGreaterThan(0));
  return runs[runs.length - 1];
}

describe("Contrôler l'archive", () => {
  it("lance un contrôle complet, montre la progression puis les parties abîmées et l'accès à Réparer", async () => {
    const onRepair = vi.fn();
    const { runs, onBack } = setup(onRepair);
    expect(screen.getByRole("heading", { name: "Contrôler jeux.vault" })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Complet · quelques minutes" })).toBeChecked();

    const run = await firstRun(runs);
    expect(run.mode).toBe("full");
    act(() => {
      run.emit({ event: "started", mode: "full", chunk_count: 4, planned: 4 });
      run.emit({ event: "progress", done: 2, planned: 4, checked: [0, 1], damaged: [] });
    });
    expect(screen.getByRole("status")).toHaveTextContent("Contrôle en cours : 2 parties sur 4.");
    expect(screen.getByRole("radio", { name: "Rapide · quelques secondes" })).toBeDisabled();
    const map = screen.getByRole("img", { name: /Carte de l'archive/ });
    expect(map).toHaveAccessibleName(/2 cases intactes, 0 endommagées, 2 pas encore contrôlées/);

    await act(async () => {
      run.emit({ event: "progress", done: 4, planned: 4, checked: [2, 3], damaged: [2] });
      run.emit({ event: "finished", report: damagedReport });
      run.resolve(damagedReport);
    });

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("1 partie endommagée sur 4.");
    expect(alert).toHaveTextContent("Bonne nouvelle : la réserve de secours permet de les réparer.");
    expect(screen.getByText("Durée du contrôle").nextSibling).toHaveTextContent("3 min 12 s");
    expect(screen.getByText("Parties intactes").nextSibling).toHaveTextContent("3");
    const files = screen.getByRole("region", { name: "Fichiers touchés" });
    expect(within(files).getByText("data.bin")).toHaveAttribute("title", "saves/slot1/data.bin");
    expect(within(files).getByText("abîmé")).toBeInTheDocument();
    expect(within(files).getByText("Les 2 autres fichiers sont intacts.")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /Carte de l'archive/ })).toHaveAccessibleName(
      /3 cases intactes, 1 endommagées, 0 pas encore contrôlées/,
    );
    const legend = screen.getByText("Intact").parentElement!.parentElement!;
    expect(legend).toHaveTextContent("Réserve de secours");
    expect(legend).not.toHaveTextContent("Pas encore contrôlé");

    fireEvent.click(within(alert).getByRole("button", { name: "Réparer" }));
    expect(onRepair).toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "← jeux.vault" }));
    expect(onBack).toHaveBeenCalled();

    // Vocabulaire : pas de jargon hors des détails techniques repliés.
    const tech = screen.getByText("Détails techniques").closest("details")!;
    tech.remove();
    expect(document.body.textContent).not.toMatch(JARGON);
  });

  it("un autre mode relance le contrôle ; une archive saine s'annonce en vert", async () => {
    const { runs } = setup();
    const full = await firstRun(runs);
    await act(async () => full.resolve({ ...healthyReport, mode: "full" }));

    fireEvent.click(screen.getByRole("radio", { name: "Rapide · quelques secondes" }));
    await vi.waitFor(() => expect(runs).toHaveLength(2));
    expect(runs[1].mode).toBe("quick");
    await act(async () => {
      runs[1].emit({ event: "started", mode: "quick", chunk_count: 4, planned: 2 });
      runs[1].emit({ event: "progress", done: 2, planned: 2, checked: [0, 3], damaged: [] });
      runs[1].resolve(healthyReport);
    });
    expect(await screen.findByText(healthyReport.message)).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Réparer" })).not.toBeInTheDocument();
    expect(screen.getByText("Durée du contrôle").nextSibling).toHaveTextContent("moins d'une seconde");
    expect(screen.getByText("Pas encore contrôlé")).toBeInTheDocument();
    expect(screen.getByText("Aucun fichier touché.")).toBeInTheDocument();
  });

  it("annule à la demande, puis relance ; quitter l'écran annule le contrôle en cours", async () => {
    const { runs, cancels, view } = setup();
    const run = await firstRun(runs);
    fireEvent.click(screen.getByRole("button", { name: "Annuler" }));
    await vi.waitFor(() => expect(cancels).toEqual(["/archives/jeux.vault"]));
    await act(async () => {
      run.emit({ event: "cancelled", done: 1 });
      run.resolve(null);
    });
    expect(await screen.findByText("Contrôle annulé. L'archive n'a pas été modifiée.")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Relancer le contrôle" }));
    await vi.waitFor(() => expect(runs).toHaveLength(2));
    view.unmount();
    await vi.waitFor(() => expect(cancels).toHaveLength(2));
  });

  it("une archive trop abîmée renvoie vers une autre copie, sans bouton Réparer", async () => {
    const { runs } = setup(vi.fn());
    const run = await firstRun(runs);
    await act(async () => run.resolve({ ...damagedReport, repairable: false }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("restaurez ces fichiers depuis une autre copie");
    expect(within(alert).queryByRole("button", { name: "Réparer" })).not.toBeInTheDocument();
  });

  it("une erreur du cœur s'affiche telle quelle", async () => {
    mockIPC((cmd) => {
      if (cmd === "archive_overview") return overview;
      if (cmd === "archive_check") throw "archive introuvable : « /archives/jeux.vault ».";
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<Check path="/archives/jeux.vault" onBack={() => {}} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("archive introuvable");
  });
});
