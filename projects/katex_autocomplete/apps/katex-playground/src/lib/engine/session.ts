/**
 * The engine's lifecycle, and the three calls of one editor state.
 *
 * @module
 */
import {
  KatexError,
  type AnalysisReport,
  type AnalyzeRequest,
  type CheckRequest,
  type CheckResult,
  type CompleteRequest,
  type CompletionResponse,
  type EngineOptions,
  type KatexEngine,
  type MathMode,
  type TriggerKind
} from "@arewecoding/katex-complete-wasm";

export type LoadEngine = (options: EngineOptions) => Promise<KatexEngine>;

export interface EditorState {
  readonly value: string;
  /** UTF-16 offsets into `value`. */
  readonly selection: { readonly start: number; readonly end: number };
  readonly mode: MathMode;
  readonly maxCandidates: number;
  readonly trigger: TriggerKind;
}

export interface Outcome {
  /** The source the responses are about. */
  readonly value: string;
  readonly requests: {
    readonly complete: CompleteRequest;
    readonly check: CheckRequest;
    readonly analyze: AnalyzeRequest;
  };
  readonly completion: CompletionResponse;
  readonly check: CheckResult;
  readonly analysis: AnalysisReport;
  /** Each around one wrapper call, so JSON both ways is counted. */
  readonly timings: {
    readonly complete: number;
    readonly check: number;
    readonly analyze: number;
  };
}

export interface Built {
  /** What the engine in use was built with. */
  readonly options: EngineOptions;
  /** Why the wanted macros were refused; the previous ones are then in use. */
  readonly macroError: string | null;
  readonly newMs: number;
}

const MEASURE_BLOCKS = 10;
const MEASURE_BLOCK_SIZE = 20;

const timed = <T>(call: () => T): [T, number] => {
  const start = performance.now();
  const result = call();

  return [result, performance.now() - start];
};

export class Session {
  readonly #load: LoadEngine;
  #engine: KatexEngine | null = null;
  #options: EngineOptions = {};
  /** Only the latest build takes effect. */
  #version = 0;

  constructor(load: LoadEngine) {
    this.#load = load;
  }

  get ready(): boolean {
    return this.#engine !== null;
  }

  /**
   * The first load. `loadMs` covers loading and a first engine; a second one is
   * then built to time `newMs` alone. A warm-up call precedes the first key.
   */
  async start(
    options: EngineOptions
  ): Promise<(Built & { readonly loadMs: number }) | null> {
    const start = performance.now();
    const first = await this.build(options);
    const loadMs = performance.now() - start;
    const built = first && (await this.build(options));

    if (!built) {
      return null;
    }

    this.#warmUp();

    return { ...built, loadMs };
  }

  /** A new engine for new options, or `null` if a later build overtook it. */
  async build(options: EngineOptions): Promise<Built | null> {
    const version = ++this.#version;
    let used = options;
    let macroError: string | null = null;
    let start = performance.now();
    let engine: KatexEngine;

    try {
      engine = await this.#load(used);
    } catch (error) {
      if (!(error instanceof KatexError) || error.code !== "invalidMacro") {
        throw error;
      }

      macroError = error.message;
      used = { ...options, macros: this.#options.macros ?? [] };
      start = performance.now();
      engine = await this.#load(used);
    }

    const newMs = performance.now() - start;

    if (version !== this.#version) {
      engine.dispose();
      return null;
    }

    this.#replace(engine, used);

    return { options: used, macroError, newMs };
  }

  run(state: EditorState): Outcome | null {
    const engine = this.#engine;

    if (!engine) {
      return null;
    }

    const { value: source, selection, mode } = state;
    const requests = {
      complete: {
        source,
        selection: { start: selection.start, end: selection.end },
        mode,
        trigger: state.trigger,
        maxCandidates: state.maxCandidates
      },
      check: { source, mode },
      analyze: { source, cursor: selection.end, mode }
    };
    const [completion, complete] = timed(() =>
      engine.complete(requests.complete)
    );
    const [check, checkMs] = timed(() => engine.check(requests.check));
    const [analysis, analyze] = timed(() => engine.analyze(requests.analyze));

    return {
      value: source,
      requests,
      completion,
      check,
      analysis,
      timings: { complete, check: checkMs, analyze }
    };
  }

  /** The mean of 200 `complete` calls, timed in blocks to beat the timer. */
  measureComplete(request: CompleteRequest): number | null {
    const engine = this.#engine;

    if (!engine) {
      return null;
    }

    let total = 0;

    for (let block = 0; block < MEASURE_BLOCKS; block += 1) {
      total += timed(() => {
        for (let call = 0; call < MEASURE_BLOCK_SIZE; call += 1) {
          engine.complete(request);
        }
      })[1];
    }

    return total / (MEASURE_BLOCKS * MEASURE_BLOCK_SIZE);
  }

  dispose(): void {
    this.#version += 1;
    this.#engine?.dispose();
    this.#engine = null;
  }

  #warmUp(): void {
    const source = "\\a";

    this.#engine?.complete({ source, selection: { start: 2, end: 2 } });
    this.#engine?.check({ source });
    this.#engine?.analyze({ source, cursor: 2 });
  }

  #replace(engine: KatexEngine, options: EngineOptions): void {
    this.#engine?.dispose();
    this.#engine = engine;
    this.#options = options;
  }
}
