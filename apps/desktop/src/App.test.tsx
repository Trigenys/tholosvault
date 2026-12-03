import { fireEvent, render, screen, within } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it } from "vitest";
import App from "./App";

describe("App", () => {
  it("affiche la navigation de la maquette, Mes archives et la version", async () => {
    mockIPC((cmd) => {
      if (cmd === "app_info") {
        return { app_version: "0.1.0", format_version: 1, min_format_version: 0 };
      }
      if (cmd === "library_list") return [];
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<App />);
    const nav = screen.getByRole("navigation", { name: "Navigation principale" });
    expect(within(nav).getAllByRole("link").map((a) => a.textContent)).toEqual([
      "Mes archives",
      "Nouvelle archive",
      "Réglages",
      "Aide et support",
    ]);
    expect(within(nav).getByRole("link", { name: "Mes archives" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("heading", { name: "Mes archives" })).toBeInTheDocument();
    expect(await screen.findByText("Version 0.1.0")).toBeInTheDocument();

    fireEvent.click(within(nav).getByRole("link", { name: "Nouvelle archive" }));
    expect(screen.getByRole("heading", { name: "Nouvelle archive" })).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Étapes" })).toBeInTheDocument();

    fireEvent.click(within(nav).getByRole("link", { name: "Réglages" }));
    expect(screen.getByRole("heading", { name: "Réglages" })).toBeInTheDocument();
  });

  it("signale clairement un cœur indisponible au lieu de rester en chargement", async () => {
    mockIPC(() => {
      throw new Error("pont IPC absent");
    });
    render(<App />);
    expect(await screen.findByText(/n'arrive pas à lire les archives/)).toBeInTheDocument();
  });
});
