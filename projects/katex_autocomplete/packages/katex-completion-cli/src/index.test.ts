import { describe, expect, it } from "vitest";

import { parseCliArgs, runCli } from "./index.js";

const makeEnvironment = () => {
  const stdout: string[] = [];
  const stderr: string[] = [];

  return {
    stdout,
    stderr,
    env: {
      stdout: (text: string) => stdout.push(text),
      stderr: (text: string) => stderr.push(text)
    }
  };
};

describe("standalone CLI", () => {
  it("prints help output successfully", async () => {
    const { stdout, stderr, env } = makeEnvironment();

    const exitCode = await runCli(["help"], env);

    expect(exitCode).toBe(0);
    expect(stderr).toEqual([]);
    expect(stdout[0]).toContain("Commands:");
  });

  it("parses analyze args with a cursor into a zero-width selection", () => {
    const invocation = parseCliArgs([
      "analyze",
      "--source",
      "\\sq",
      "--cursor",
      "3",
      "--json"
    ]);

    expect(invocation.command).toBe("analyze");
    if (invocation.command === "analyze") {
      expect(invocation.selection).toEqual({ start: 3, end: 3 });
      expect(invocation.outputMode).toBe("json");
    }
  });

  it("prints deterministic completion results as JSON", async () => {
    const { stdout, stderr, env } = makeEnvironment();

    const exitCode = await runCli(
      ["complete", "--source", "\\sq", "--cursor", "3", "--json"],
      env
    );

    expect(exitCode).toBe(0);
    expect(stderr).toEqual([]);
    expect(stdout).toHaveLength(1);
    expect(stdout[0]).toContain("\\sqrt{}");
  });

  it("prints validation errors in text mode", async () => {
    const { stdout, env } = makeEnvironment();

    const exitCode = await runCli(["validate", "--source", "\\frac{"], env);

    expect(exitCode).toBe(0);
    expect(stdout[0]).toContain("valid: false");
  });

  it("returns a failing exit code for invalid invocations", async () => {
    const { stderr, env } = makeEnvironment();

    const exitCode = await runCli(["complete", "--source", "\\sq"], env);

    expect(exitCode).toBe(1);
    expect(stderr[0]).toContain("require --cursor or --selection");
    expect(stderr.at(-1)).toContain("Commands:");
  });

  it("rejects invalid scope kinds", async () => {
    const { stderr, env } = makeEnvironment();

    const exitCode = await runCli(
      [
        "complete",
        "--source",
        "\\sq",
        "--cursor",
        "3",
        "--scope-kind",
        "note"
      ],
      env
    );

    expect(exitCode).toBe(1);
    expect(stderr[0]).toContain("--scope-kind must be");
  });
});
