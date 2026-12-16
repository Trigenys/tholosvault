import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import type { DriverStatus, MountInfo } from "../lib/api";
import Mount from "./Mount";

// Libellés de référence : docs/produit/maquette-desktop.md (écran 7 et vocabulaire).
const JARGON = /monter|montage|mount|fuse|winfsp|pilote/i;

const linuxReady: DriverStatus = {
  state: "ready",
  os: "linux",
  driver: "fuse3",
  message: "Le composant d'ouverture est installé : vos archives peuvent s'ouvrir comme un lecteur.",
  install_hint: null,
  install_url: null,
  detail: null,
};

const windowsReady: DriverStatus = { ...linuxReady, os: "windows", driver: "WinFsp" };

const info = (path: string, mountpoint: string): MountInfo => ({
  path,
  mountpoint,
  read_only: true,
  backend: "FUSE",
  files: 3,
  bytes: 4_800_000,
  mounted_at: 1_765_000_000,
});

function setup(opts: {
  driver: DriverStatus | null;
  path?: string | null;
  unmountError?: string;
  revealError?: string;
}) {
  let mounted: MountInfo[] = [info("/archives/jeux-2026.vault", "/run/user/1000/lecteurs/jeux-2026")];
  const requests: { path: string; mountpoint: string | null }[] = [];
  const revealed: string[] = [];
  mockIPC((cmd, args) => {
    const a = args as { path: string; request: { path: string; mountpoint: string | null } };
    if (cmd === "mounts_list") return mounted;
    if (cmd === "archive_mount") {
      requests.push(a.request);
      const m = info(a.request.path, a.request.mountpoint ?? "/run/user/1000/lecteurs/photos");
      mounted = [...mounted, m];
      return m;
    }
    if (cmd === "mount_reveal") {
      if (opts.revealError) throw opts.revealError;
      revealed.push(a.path);
      return mounted.find((x) => x.path === a.path)!.mountpoint;
    }
    if (cmd === "archive_unmount") {
      if (opts.unmountError) throw opts.unmountError;
      const m = mounted.find((x) => x.path === a.path)!;
      mounted = mounted.filter((x) => x.path !== a.path);
      return { path: m.path, mountpoint: m.mountpoint, removed_mountpoint: true, message: `Lecteur « ${m.mountpoint} » fermé.` };
    }
    throw new Error(`commande inattendue : ${cmd}`);
  });
  const onBack = vi.fn();
  const onRetryDriver = vi.fn();
  render(
    <Mount
      path={opts.path === undefined ? "/archives/photos.vault" : opts.path}
      driver={opts.driver}
      onRetryDriver={onRetryDriver}
      onBack={onBack}
    />,
  );
  return { requests, revealed, onBack, onRetryDriver };
}

describe("Ouvrir comme un lecteur", () => {
  it("ouvre en lecture seule, liste les lecteurs ouverts et ferme un lecteur", async () => {
    const { requests, onBack } = setup({ driver: linuxReady });
    expect(screen.getByRole("heading", { name: "Ouvrir comme un lecteur" })).toBeInTheDocument();
    expect(screen.getByText(/apparaît dans votre gestionnaire de fichiers comme une clé USB/)).toBeInTheDocument();
    const card = screen.getByRole("region", { name: "Ouvrir photos.vault" });
    const ro = within(card).getByRole("checkbox", { name: /Lecture seule/ });
    expect(ro).toBeChecked();
    expect(ro).toBeDisabled();
    expect(within(card).queryByLabelText("Lettre du lecteur")).not.toBeInTheDocument();

    const list = screen.getByRole("region", { name: "Ouvertes en ce moment" });
    expect(await within(list).findByText("jeux-2026.vault sur /run/user/1000/lecteurs/jeux-2026")).toBeInTheDocument();
    expect(within(list).getByText(/Fonctionne normalement/)).toBeInTheDocument();
    expect(screen.getByText("Impossible de fermer ?")).toBeInTheDocument();

    fireEvent.click(within(card).getByRole("button", { name: "Ouvrir" }));
    expect(await screen.findByRole("status")).toHaveTextContent(
      "photos.vault est ouverte sur /run/user/1000/lecteurs/photos, en lecture seule.",
    );
    expect(requests).toEqual([{ path: "/archives/photos.vault", mountpoint: null }]);
    expect(await within(card).findByText("Déjà ouverte sur /run/user/1000/lecteurs/photos.")).toBeInTheDocument();

    const row = within(list).getByText("jeux-2026.vault sur /run/user/1000/lecteurs/jeux-2026").closest(".mount-row")!;
    fireEvent.click(within(row as HTMLElement).getByRole("button", { name: "Fermer" }));
    expect(await screen.findByText("Lecteur « /run/user/1000/lecteurs/jeux-2026 » fermé.")).toBeInTheDocument();
    await vi.waitFor(() => expect(within(list).queryByText(/jeux-2026.vault sur/)).not.toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "← photos.vault" }));
    expect(onBack).toHaveBeenCalled();
    expect(document.body.textContent).not.toMatch(JARGON);
  });

  it("sous Windows, propose la lettre du lecteur et l'envoie au cœur", async () => {
    const { requests } = setup({ driver: windowsReady });
    expect(screen.getByText(/apparaît dans l'Explorateur comme une clé USB/)).toBeInTheDocument();
    const select = screen.getByLabelText("Lettre du lecteur");
    expect(select).toHaveValue("");
    fireEvent.change(select, { target: { value: "F:" } });
    fireEvent.click(screen.getByRole("button", { name: "Ouvrir sur F:" }));
    await vi.waitFor(() => expect(requests).toEqual([{ path: "/archives/photos.vault", mountpoint: "F:" }]));
  });

  it("composant d'ouverture absent : explique quoi installer, désactive l'ouverture et relance la détection", async () => {
    const { onRetryDriver } = setup({
      driver: {
        ...windowsReady,
        state: "missing",
        message: "Le composant d'ouverture n'est pas installé : vos archives restent utilisables (contenu, contrôle, extraction), mais ne peuvent pas s'ouvrir comme un lecteur.",
        install_hint: "Installez WinFsp depuis winfsp.dev (installeur officiel, gratuit), puis relancez la détection.",
        install_url: "https://winfsp.dev/rel/",
        detail: "pilote WinFsp indisponible : DLL absente",
      },
    });
    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent("Le composant d'ouverture n'est pas installé");
    expect(alert).toHaveTextContent("https://winfsp.dev/rel/");
    expect(screen.getByRole("button", { name: "Ouvrir" })).toBeDisabled();
    fireEvent.click(within(alert).getByRole("button", { name: "Relancer la détection" }));
    expect(onRetryDriver).toHaveBeenCalled();
    const tech = screen.getByText("Détails techniques").closest("details")!;
    expect(tech).not.toHaveAttribute("open");
  });

  it("fermeture refusée : le message du cœur s'affiche, le lecteur reste listé", async () => {
    setup({
      driver: linuxReady,
      path: null,
      unmountError: "Impossible de fermer le lecteur « /run/user/1000/lecteurs/jeux-2026 » (occupé). Fermez les fenêtres et programmes qui utilisent des fichiers de ce lecteur, puis réessayez.",
    });
    expect(screen.queryByRole("region", { name: /^Ouvrir / })).not.toBeInTheDocument();
    const list = screen.getByRole("region", { name: "Ouvertes en ce moment" });
    fireEvent.click(await within(list).findByRole("button", { name: "Fermer" }));
    expect(await within(list).findByRole("alert")).toHaveTextContent("Impossible de fermer le lecteur");
    expect(within(list).getByText(/jeux-2026.vault sur/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "← Mes archives" })).toBeInTheDocument();
  });

  it("affiche un lecteur ouvert dans le gestionnaire de fichiers en ne transmettant que l'archive", async () => {
    const { revealed } = setup({ driver: linuxReady, path: null });
    const list = screen.getByRole("region", { name: "Ouvertes en ce moment" });
    fireEvent.click(await within(list).findByRole("button", { name: "Afficher dans votre gestionnaire de fichiers" }));
    await vi.waitFor(() => expect(revealed).toEqual(["/archives/jeux-2026.vault"]));
    expect(within(list).queryByRole("alert")).not.toBeInTheDocument();
  });

  it("sous Windows, le bouton porte le libellé de la maquette ; un échec s'affiche sans fermer le lecteur", async () => {
    setup({
      driver: windowsReady,
      path: null,
      revealError: "aucun gestionnaire de fichiers n'a répondu : ouvrez « E:\\ » à la main.",
    });
    const list = screen.getByRole("region", { name: "Ouvertes en ce moment" });
    fireEvent.click(await within(list).findByRole("button", { name: "Afficher dans l'Explorateur" }));
    expect(await within(list).findByRole("alert")).toHaveTextContent("ouvrez « E:\\ » à la main");
    expect(within(list).getByText(/jeux-2026.vault sur/)).toBeInTheDocument();
  });
});
