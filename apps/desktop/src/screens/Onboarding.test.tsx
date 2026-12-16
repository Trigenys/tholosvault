import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import type { DriverStatus } from "../lib/api";
import Onboarding from "./Onboarding";

// Libellés de référence : docs/produit/maquette-desktop.md (écran 2) et planche « Onboarding ».
const missingWinFsp: DriverStatus = {
  state: "missing",
  os: "windows",
  driver: "WinFsp",
  message: "Le composant d'ouverture n'est pas installé.",
  install_hint: "Installez WinFsp depuis winfsp.dev (installeur officiel, gratuit), puis relancez la détection.",
  install_url: "https://winfsp.dev/rel/",
  detail: null,
};

function setup(driver: DriverStatus | null, opts: { installError?: string } = {}) {
  const opened: string[] = [];
  mockIPC((cmd) => {
    if (cmd === "driver_open_install_page") {
      if (opts.installError) throw opts.installError;
      opened.push("https://winfsp.dev/rel/");
      return "https://winfsp.dev/rel/";
    }
    throw new Error(`commande inattendue : ${cmd}`);
  });
  const onFinish = vi.fn();
  const onCheckDriver = vi.fn();
  render(<Onboarding driver={driver} driverError={null} onCheckDriver={onCheckDriver} onFinish={onFinish} />);
  return { opened, onFinish, onCheckDriver };
}

const next = () => fireEvent.click(screen.getByRole("button", { name: "Continuer" }));

describe("Premier lancement", () => {
  it("trois étapes : bienvenue, composant d'ouverture, c'est prêt", () => {
    const { onFinish } = setup(missingWinFsp);
    expect(screen.getByText("Étape 1 sur 3")).toBeInTheDocument();
    const steps = screen.getByRole("list", { name: "Étapes" });
    expect(within(steps).getAllByRole("listitem").map((li) => li.textContent)).toEqual([
      "Bienvenue",
      "Composant d’ouverture",
      "C’est prêt",
    ]);
    expect(screen.queryByRole("button", { name: "Retour" })).not.toBeInTheDocument();
    next();
    expect(screen.getByText("Étape 2 sur 3")).toBeInTheDocument();
    expect(within(steps).getAllByRole("listitem")[1]).toHaveAttribute("aria-current", "step");
    next();
    expect(screen.getByRole("heading", { name: "C’est prêt" })).toBeInTheDocument();
    expect(screen.getByText(/pourra être installé plus tard, depuis Réglages/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Retour" }));
    expect(screen.getByText("Étape 2 sur 3")).toBeInTheDocument();
    next();
    fireEvent.click(screen.getByRole("button", { name: "Aller à Mes archives" }));
    expect(onFinish).toHaveBeenCalledWith("archives");
  });

  it("Windows sans WinFsp : textes de la maquette, « Installer (1 minute) » ouvre la page officielle", async () => {
    const { opened, onCheckDriver } = setup(missingWinFsp);
    next();
    expect(screen.getByRole("heading", { name: "Une dernière chose : le composant d’ouverture" })).toBeInTheDocument();
    expect(
      screen.getByText(
        "Pour ouvrir une archive comme une clé USB, Windows a besoin d’un petit composant gratuit, WinFsp. Sans lui, vous pouvez quand même créer, contrôler et réparer vos archives.",
      ),
    ).toBeInTheDocument();
    const box = screen.getByRole("status", { name: "État du composant d’ouverture" });
    expect(within(box).getByText("Votre ordinateur")).toBeInTheDocument();
    expect(within(box).getByText("Windows")).toBeInTheDocument();
    expect(within(box).getByText("WinFsp")).toBeInTheDocument();
    expect(within(box).getByText("Pas encore installé")).toBeInTheDocument();
    expect(screen.getByText("Sur Mac ou Linux, l’app propose automatiquement l’équivalent.")).toBeInTheDocument();
    expect(screen.getByText("Bon à savoir pour les joueurs")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Plus tard" })).toBeInTheDocument();
    expect(within(screen.getByRole("list", { name: "Étapes" })).getAllByRole("listitem")[0]).toHaveClass("done");

    fireEvent.click(within(box).getByRole("button", { name: "Installer (1 minute)" }));
    expect(await screen.findByText(/La page d’installation s’est ouverte/)).toBeInTheDocument();
    expect(opened).toEqual(["https://winfsp.dev/rel/"]);
    fireEvent.click(screen.getByRole("button", { name: "Relancer la détection" }));
    expect(onCheckDriver).toHaveBeenCalled();
  });

  it("Linux sans fuse3 : la marche à suivre remplace le bouton d'installation", () => {
    setup({
      ...missingWinFsp,
      os: "linux",
      driver: "fuse3",
      install_hint: "Installez fuse3 (ex. `sudo apt install fuse3`), puis relancez la détection.",
      install_url: null,
    });
    next();
    expect(screen.getByText(/Linux a besoin d’un petit composant gratuit, fuse3/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Installer (1 minute)" })).not.toBeInTheDocument();
    expect(screen.getByText(/sudo apt install fuse3/)).toBeInTheDocument();
    expect(screen.queryByText(/Sur Mac ou Linux/)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Relancer la détection" })).toBeInTheDocument();
  });

  it("composant déjà prêt : rien à installer ni à remettre à plus tard", () => {
    const { onFinish } = setup({ ...missingWinFsp, os: "linux", driver: "fuse3", state: "ready", install_hint: null, install_url: null });
    next();
    expect(screen.getByText("Installé")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Installer/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Plus tard" })).not.toBeInTheDocument();
    next();
    expect(screen.queryByText(/pourra être installé plus tard/)).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Créer ma première archive" }));
    expect(onFinish).toHaveBeenCalledWith("create");
  });

  it("échec de l'ouverture du navigateur : message affiché, l'accueil continue", async () => {
    setup(missingWinFsp, { installError: "aucun navigateur n'a répondu : ouvrez https://winfsp.dev/rel/ à la main." });
    next();
    fireEvent.click(screen.getByRole("button", { name: "Installer (1 minute)" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("ouvrez https://winfsp.dev/rel/ à la main");
    next();
    expect(screen.getByRole("heading", { name: "C’est prêt" })).toBeInTheDocument();
  });
});
