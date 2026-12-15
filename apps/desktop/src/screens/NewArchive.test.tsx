import { act, fireEvent, render, screen, within } from "@testing-library/react";
import type { Channel } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import { readable } from "../test/fixtures";
import type { CreateEvent } from "../lib/api";
import NewArchive, { applyCreateEvent, defaultDestination, remainingText } from "./NewArchive";

// Libellés de référence : docs/produit/maquette-desktop.md (écran 3 et vocabulaire).
const JARGON = /parité|racine|ratio|monter|zstd|niveau|morceau|merkle/i;

const created = {
  files: 3,
  input_bytes: 4_800_000,
  archive_bytes: 1_200_000,
  parity_bytes: 50_000,
  item: { ...readable, path: "/photos.vault", name: "photos.vault" },
};

function setup(onCreate: (req: Record<string, unknown>) => unknown) {
  const calls: { cmd: string; args: unknown }[] = [];
  mockIPC((cmd, args) => {
    calls.push({ cmd, args });
    if (cmd === "plugin:dialog|open") return "/home/ana/photos";
    if (cmd === "plugin:dialog|save") return "/backup/photos.vault";
    if (cmd === "folder_stats") return { files: 3, bytes: 4_800_000 };
    if (cmd === "archive_create") return onCreate((args as { request: Record<string, unknown> }).request);
    throw new Error(`commande inattendue : ${cmd}`);
  });
  const onOpen = vi.fn();
  render(<NewArchive onOpen={onOpen} />);
  return { calls, onOpen };
}

const next = () => fireEvent.click(screen.getByRole("button", { name: "Continuer" }));

describe("Nouvelle archive", () => {
  it("guide en 4 étapes et crée l'archive avec les choix faits", async () => {
    const requests: Record<string, unknown>[] = [];
    const { onOpen } = setup((req) => {
      requests.push(req);
      return created;
    });

    const steps = screen.getByRole("list", { name: "Étapes" });
    expect(within(steps).getAllByRole("listitem").map((li) => li.textContent)).toEqual([
      "1Contenu",
      "2Type de contenu",
      "3Réserve de secours",
      "4Récapitulatif",
    ]);
    expect(screen.getByRole("button", { name: "Continuer" })).toBeDisabled();

    fireEvent.click(screen.getByRole("button", { name: "Choisir un dossier…" }));
    expect(await screen.findByText("3 fichiers · 4,8 Mo")).toBeInTheDocument();
    next();

    fireEvent.click(screen.getByRole("radio", { name: /Photos, vidéos, musique, jeux/ }));
    next();

    expect(screen.getByRole("radio", { name: /5 % \(recommandé\)/ })).toBeChecked();
    fireEvent.click(screen.getByRole("radio", { name: /10 %/ }));
    next();

    expect(screen.getByRole("heading", { name: "Ce que vous obtiendrez" })).toBeInTheDocument();
    expect(screen.getByText(/Réserve de secours de 10 %/)).toBeInTheDocument();
    expect(screen.getByLabelText("Emplacement de l'archive")).toHaveValue("/home/ana/photos.vault");
    expect(document.body.textContent).not.toMatch(JARGON);

    fireEvent.click(screen.getByRole("button", { name: "Créer l'archive" }));
    expect(await screen.findByRole("heading", { name: "Votre archive est prête" })).toBeInTheDocument();
    expect(requests).toEqual([
      {
        source: "/home/ana/photos",
        dest: "/home/ana/photos.vault",
        profile: "compressed",
        reservePercent: 10,
        replace: false,
      },
    ]);
    expect(screen.getByText("75 %")).toBeInTheDocument();
    expect(screen.getByText("au lieu de 4,8 Mo")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Voir le contenu" }));
    expect(onOpen).toHaveBeenCalledWith("/photos.vault");
  });

  it("ne remplace un fichier existant qu'après confirmation", async () => {
    const requests: Record<string, unknown>[] = [];
    setup((req) => {
      requests.push(req);
      if (!req.replace) throw "« /home/ana/photos.vault » existe déjà. Choisissez un autre nom ou confirmez le remplacement.";
      return created;
    });
    fireEvent.click(screen.getByRole("button", { name: "Choisir un dossier…" }));
    await screen.findByText("3 fichiers · 4,8 Mo");
    next();
    next();
    next();
    fireEvent.click(screen.getByRole("button", { name: "Créer l'archive" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("existe déjà");
    fireEvent.click(screen.getByRole("button", { name: "Remplacer le fichier existant" }));
    await screen.findByRole("heading", { name: "Votre archive est prête" });
    expect(requests.map((r) => r.replace)).toEqual([false, true]);
  });

  it("l'emplacement choisi dans le dialogue système vaut confirmation", async () => {
    const requests: Record<string, unknown>[] = [];
    setup((req) => {
      requests.push(req);
      return created;
    });
    fireEvent.click(screen.getByRole("button", { name: "Choisir un dossier…" }));
    await screen.findByText("3 fichiers · 4,8 Mo");
    next();
    next();
    next();
    fireEvent.click(screen.getByRole("button", { name: "Changer l'emplacement…" }));
    await vi.waitFor(() =>
      expect(screen.getByLabelText("Emplacement de l'archive")).toHaveValue("/backup/photos.vault"),
    );
    fireEvent.click(screen.getByRole("button", { name: "Créer l'archive" }));
    await screen.findByRole("heading", { name: "Votre archive est prête" });
    expect(requests[0]).toMatchObject({ dest: "/backup/photos.vault", replace: true, profile: "mixed", reservePercent: 5 });
  });

  it("propose un fichier .vault à côté du dossier", () => {
    expect(defaultDestination("/home/ana/photos/")).toBe("/home/ana/photos.vault");
    expect(defaultDestination("C:\Users\ana\Jeux")).toBe("C:\Users\ana\Jeux.vault");
  });

  it("montre la progression par étape pendant la création, puis le bilan", async () => {
    let emit: (e: CreateEvent) => void = () => {};
    let finish: (r: unknown) => void = () => {};
    mockIPC((cmd, args) => {
      if (cmd === "plugin:dialog|open") return "/home/ana/photos";
      if (cmd === "folder_stats") return { files: 3, bytes: 4_800_000 };
      if (cmd === "archive_create") {
        const a = args as { onEvent: Channel<CreateEvent> };
        emit = (e) => a.onEvent.onmessage(e);
        return new Promise((resolve) => {
          finish = resolve;
        });
      }
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<NewArchive onOpen={() => {}} />);
    fireEvent.click(screen.getByRole("button", { name: "Choisir un dossier…" }));
    await screen.findByText("3 fichiers · 4,8 Mo");
    next();
    next();
    next();
    fireEvent.click(screen.getByRole("button", { name: "Créer l'archive" }));

    const panel = await screen.findByRole("region", { name: "Création en cours" });
    expect(within(panel).getByRole("button", { name: "Arrêter" })).toBeEnabled();
    act(() => {
      emit({ event: "started", files: 3, bytes: 4_800_000, steps: ["reading", "tables", "reserve", "finishing"] });
      emit({ event: "progress", files_done: 1, files: 3, bytes_done: 2_976_000, bytes: 4_800_000 });
    });
    const stages = within(panel).getByRole("list", { name: "Étapes de la création" });
    expect(within(stages).getAllByRole("listitem").map((li) => li.textContent)).toEqual([
      "Lecture et compression\u00a062\u00a0%",
      "Rangement des fichiers",
      "Réserve de secours",
      "Finalisation",
    ]);
    expect(within(stages).getByRole("progressbar", { name: "Lecture et compression" })).toHaveAttribute(
      "aria-valuenow",
      "62",
    );
    expect(screen.getByRole("button", { name: "Retour" })).toBeDisabled();

    act(() => emit({ event: "step", step: "reserve" }));
    expect(within(stages).getAllByRole("listitem").map((li) => li.textContent)).toEqual([
      "Lecture et compression ✓",
      "Rangement des fichiers ✓",
      "Réserve de secours…",
      "Finalisation",
    ]);
    expect(document.body.textContent).not.toMatch(JARGON);

    await act(async () => {
      emit({
        event: "finished",
        summary: { files: 3, input_bytes: 4_800_000, archive_bytes: 1_200_000, parity_bytes: 50_000, elapsed_ms: 900 },
      });
      finish(created);
    });
    expect(await screen.findByRole("heading", { name: "Votre archive est prête" })).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Création en cours" })).not.toBeInTheDocument();
  });

  it("« Arrêter » demande l'arrêt au cœur et annonce que rien n'a été créé", async () => {
    const cancels: string[] = [];
    let finish: (r: unknown) => void = () => {};
    mockIPC((cmd, args) => {
      if (cmd === "plugin:dialog|open") return "/home/ana/photos";
      if (cmd === "folder_stats") return { files: 3, bytes: 4_800_000 };
      if (cmd === "archive_create") {
        return new Promise((resolve) => {
          finish = resolve;
        });
      }
      if (cmd === "archive_create_cancel") {
        cancels.push((args as { dest: string }).dest);
        return true;
      }
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<NewArchive onOpen={() => {}} />);
    fireEvent.click(screen.getByRole("button", { name: "Choisir un dossier…" }));
    await screen.findByText("3 fichiers · 4,8 Mo");
    next();
    next();
    next();
    fireEvent.click(screen.getByRole("button", { name: "Créer l'archive" }));
    fireEvent.click(await screen.findByRole("button", { name: "Arrêter" }));
    expect(await screen.findByRole("button", { name: "Arrêt demandé…" })).toBeDisabled();
    expect(cancels).toEqual(["/home/ana/photos.vault"]);

    await act(async () => finish(null));
    expect(await screen.findByRole("status")).toHaveTextContent(
      "Création arrêtée : aucun fichier n'a été créé ni remplacé.",
    );
    expect(screen.queryByRole("heading", { name: "Votre archive est prête" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Créer l'archive" })).toBeEnabled();
  });

  it("estime le temps restant d'après le débit observé pendant la lecture", () => {
    let p = applyCreateEvent(null, { event: "started", files: 2, bytes: 1000, steps: ["reading", "finishing"] }, 0)!;
    expect(remainingText(p)).toBe("");
    p = applyCreateEvent(p, { event: "progress", files_done: 1, files: 2, bytes_done: 250, bytes: 1000 }, 60_000)!;
    expect(remainingText(p)).toBe("encore 3 min environ");
    p = applyCreateEvent(p, { event: "step", step: "finishing" }, 61_000)!;
    expect(remainingText(p)).toBe("");
    // Un événement de progression sans « started » préalable est ignoré.
    expect(applyCreateEvent(null, { event: "progress", files_done: 0, files: 1, bytes_done: 0, bytes: 1 }, 0)).toBeNull();
  });
});
