import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import App from "./App";
import { readable } from "./test/fixtures";

describe("App", () => {
  it("affiche la navigation de la maquette, Mes archives et la version", async () => {
    mockIPC((cmd) => {
      if (cmd === "first_run_status") return { completed: true, completed_at: 1_765_000_000 };
      if (cmd === "app_info") {
        return { app_version: "0.1.0", format_version: 1, min_format_version: 0 };
      }
      if (cmd === "library_list") return [];
      if (cmd === "mounts_list") return [];
      if (cmd === "mount_driver_status") {
        return { state: "ready", os: "linux", driver: "fuse3", message: "", install_hint: null, install_url: null, detail: null };
      }
      if (cmd === "settings_get") {
        return { default_profile: "mixed", default_reserve_percent: 5, mount_dir: null, usage_statistics: false };
      }
      if (cmd === "history_list") return [];
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<App />);
    const nav = await screen.findByRole("navigation", { name: "Navigation principale" });
    expect(within(nav).getAllByRole("link").map((a) => a.textContent)).toEqual([
      "Mes archives",
      "Nouvelle archive",
      "Réglages",
      "Aide et support",
    ]);
    expect(within(nav).getByRole("link", { name: "Mes archives" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("heading", { name: "Mes archives" })).toBeInTheDocument();
    expect(await screen.findByText("Version 0.1.0")).toBeInTheDocument();
    // Maquette, écran 1 : état du composant d'ouverture en bas de la navigation.
    expect(await within(nav).findByText("Ouverture comme lecteur : prête")).toBeInTheDocument();

    fireEvent.click(within(nav).getByRole("link", { name: "Nouvelle archive" }));
    expect(screen.getByRole("heading", { name: "Nouvelle archive" })).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Étapes" })).toBeInTheDocument();

    fireEvent.click(within(nav).getByRole("link", { name: "Réglages" }));
    expect(screen.getByRole("heading", { name: "Réglages" })).toBeInTheDocument();
    expect(await screen.findByText("Composant fuse3 installé et prêt")).toBeInTheDocument();
    expect(await screen.findByText("Version 0.1.0", { selector: "main span" })).toBeInTheDocument();

    // Maquette : « Aide et support » mène au même écran, section d'aide.
    fireEvent.click(within(nav).getByRole("link", { name: "Aide et support" }));
    expect(within(nav).getByRole("link", { name: "Aide et support" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("region", { name: "Aide et support" })).toBeInTheDocument();
  });

  it("cherche les mises à jour au démarrage si le réglage est coché, et l'affiche dans Réglages", async () => {
    const calls: string[] = [];
    let checkUpdates = true;
    const mock = () =>
      mockIPC((cmd) => {
        calls.push(cmd);
        if (cmd === "first_run_status") return { completed: true, completed_at: 1_765_000_000 };
        if (cmd === "app_info") return { app_version: "0.1.0", format_version: 1, min_format_version: 0 };
        if (cmd === "library_list" || cmd === "mounts_list" || cmd === "history_list") return [];
        if (cmd === "mount_driver_status") {
          return { state: "ready", os: "linux", driver: "fuse3", message: "", install_hint: null, install_url: null, detail: null };
        }
        if (cmd === "settings_get") {
          return {
            default_profile: "mixed",
            default_reserve_percent: 5,
            mount_dir: null,
            usage_statistics: false,
            preferred_drive_letter: null,
            speed: "auto",
            check_updates_at_startup: checkUpdates,
          };
        }
        if (cmd === "updates_check") {
          return { current: "0.1.0", latest: "0.1.0", state: "up_to_date", release_url: "https://github.com/Trigenys/tholosvault/releases/tag/v0.1.0" };
        }
        throw new Error(`commande inattendue : ${cmd}`);
      });
    mock();
    const { unmount } = render(<App />);
    const nav = await screen.findByRole("navigation", { name: "Navigation principale" });
    fireEvent.click(within(nav).getByRole("link", { name: "Réglages" }));
    expect(await screen.findByRole("status", { name: "Version de l'app" })).toHaveTextContent("Version 0.1.0 · à jour");
    expect(calls.filter((c) => c === "updates_check")).toHaveLength(1);
    unmount();

    // Réglage décoché : aucune requête vers GitHub.
    calls.length = 0;
    checkUpdates = false;
    mock();
    render(<App />);
    await screen.findByRole("navigation", { name: "Navigation principale" });
    await vi.waitFor(() => expect(calls).toContain("settings_get"));
    expect(calls).not.toContain("updates_check");
  });

  it("« Ouvrir » d'une archive mène à l'écran 7 et affiche l'état du composant d'ouverture", async () => {
    mockIPC((cmd) => {
      if (cmd === "first_run_status") return { completed: true, completed_at: 1_765_000_000 };
      if (cmd === "app_info") return { app_version: "0.1.0", format_version: 1, min_format_version: 0 };
      if (cmd === "library_list") return [readable];
      if (cmd === "mounts_list") return [];
      if (cmd === "mount_driver_status") {
        return { state: "ready", os: "linux", driver: "fuse3", message: "", install_hint: null, install_url: null, detail: null };
      }
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Ouvrir" }));
    expect(screen.getByRole("heading", { name: "Ouvrir comme un lecteur" })).toBeInTheDocument();
    const nav = screen.getByRole("navigation", { name: "Navigation principale" });
    expect(await within(nav).findByText("Ouverture comme lecteur : prête")).toBeInTheDocument();
    expect(within(nav).getByRole("link", { name: "Mes archives" })).toHaveAttribute("aria-current", "page");
    fireEvent.click(screen.getByRole("button", { name: "← jeux.vault" }));
    expect(screen.getByRole("heading", { name: "Mes archives" })).toBeInTheDocument();
  });

  it("« Réparer » depuis Mes archives mène à l'écran 6, et le retour ramène à Mes archives", async () => {
    const damaged = {
      ...readable,
      status: "needs_repair",
      last_check: {
        at: Math.floor(Date.now() / 1000) - 300,
        source: "full_check",
        healthy: false,
        repairable: true,
        damaged_chunks: 4,
        affected_files: 3,
        file_len: 1,
        file_modified_ms: 1,
      },
    };
    mockIPC((cmd) => {
      if (cmd === "first_run_status") return { completed: true, completed_at: 1_765_000_000 };
      if (cmd === "app_info") return { app_version: "0.1.0", format_version: 1, min_format_version: 0 };
      if (cmd === "library_list") return [damaged];
      if (cmd === "mounts_list") return [];
      if (cmd === "mount_driver_status") {
        return { state: "ready", os: "linux", driver: "fuse3", message: "", install_hint: null, install_url: null, detail: null };
      }
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<App />);
    const row = (await screen.findByRole("button", { name: "jeux.vault" })).closest("tr")!;
    fireEvent.click(within(row).getByRole("button", { name: "Réparer" }));
    expect(screen.getByRole("heading", { name: "Réparer jeux.vault" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "← Mes archives" }));
    expect(screen.getByRole("heading", { name: "Mes archives" })).toBeInTheDocument();
  });

  it("signale clairement un cœur indisponible au lieu de rester en chargement", async () => {
    mockIPC(() => {
      throw new Error("pont IPC absent");
    });
    render(<App />);
    expect(await screen.findByText(/n'arrive pas à lire les archives/)).toBeInTheDocument();
  });

  it("premier lancement : l'accueil passe avant Mes archives, puis n'est plus proposé", async () => {
    let completed = false;
    let completions = 0;
    mockIPC((cmd) => {
      if (cmd === "first_run_status") return { completed, completed_at: completed ? 1 : null };
      if (cmd === "first_run_complete") {
        completed = true;
        completions += 1;
        return { completed: true, completed_at: 1 };
      }
      if (cmd === "app_info") return { app_version: "0.1.0", format_version: 1, min_format_version: 0 };
      if (cmd === "library_list") return [];
      if (cmd === "mounts_list") return [];
      if (cmd === "settings_get") {
        return { default_profile: "mixed", default_reserve_percent: 5, mount_dir: null, usage_statistics: false };
      }
      if (cmd === "mount_driver_status") {
        return { state: "ready", os: "linux", driver: "fuse3", message: "", install_hint: null, install_url: null, detail: null };
      }
      throw new Error(`commande inattendue : ${cmd}`);
    });
    const { unmount } = render(<App />);
    expect(await screen.findByRole("heading", { name: "Bienvenue dans tholosvault" })).toBeInTheDocument();
    expect(screen.queryByRole("navigation", { name: "Navigation principale" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Continuer" }));
    expect(await screen.findByText("Installé")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Continuer" }));
    fireEvent.click(screen.getByRole("button", { name: "Créer ma première archive" }));
    expect(await screen.findByRole("heading", { name: "Nouvelle archive" })).toBeInTheDocument();
    expect(completions).toBe(1);
    unmount();

    render(<App />);
    expect(await screen.findByRole("heading", { name: "Mes archives" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Bienvenue dans tholosvault" })).not.toBeInTheDocument();
  });
});
