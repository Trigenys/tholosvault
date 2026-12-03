import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import { readable } from "../test/fixtures";
import NewArchive, { defaultDestination } from "./NewArchive";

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
});
