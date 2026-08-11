// @vitest-environment jsdom

import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";

import PlaygroundShell from "./PlaygroundShell.svelte";

describe("PlaygroundShell", () => {
  it("renders the standalone playground shell with its core panels", () => {
    render(PlaygroundShell, {
      health: null,
      result: null,
      pending: false,
      error: null
    });

    expect(
      screen.getByRole("heading", { name: "KaTeX Playground" })
    ).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Completions" })).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Validation" })).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Analyzer" })).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Preview" })).toBeTruthy();
  });
});
