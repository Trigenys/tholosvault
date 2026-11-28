import { render, screen } from "@testing-library/react";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it } from "vitest";
import App from "./App";

describe("App", () => {
  it("affiche la bibliothèque et les versions renvoyées par le cœur", async () => {
    mockIPC((cmd) => {
      if (cmd === "app_info") {
        return { app_version: "0.1.0", format_version: 1, min_format_version: 0 };
      }
      if (cmd === "library_list") return [];
      throw new Error(`commande inattendue : ${cmd}`);
    });
    render(<App />);
    expect(screen.getByRole("heading", { name: "Bibliothèque" })).toBeInTheDocument();
    expect(await screen.findByText(/App 0\.1\.0 · format v1/)).toBeInTheDocument();
  });

  it("signale un cœur indisponible au lieu de rester en chargement", async () => {
    mockIPC(() => {
      throw new Error("pont IPC absent");
    });
    render(<App />);
    expect(await screen.findByText(/Cœur indisponible/)).toBeInTheDocument();
  });
});
