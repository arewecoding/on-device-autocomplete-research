/**
 * The `katex-complete` engine in WebAssembly.
 *
 * Call {@link init} once (in Node, `initNode` from the `./node` subpath), then
 * {@link createEngine}. Every call is synchronous and answers as the native
 * library does. A failure is a {@link KatexError}.
 *
 * @module
 */
import initGlue, {
  initSync as initGlueSync,
  katexVersion as glueKatexVersion,
  WasmEngine,
} from "../wasm/katex_complete.js";
import type {
  AnalysisReport,
  AnalyzeRequest,
  CheckRequest,
  CheckResult,
  CompleteRequest,
  CompletionResponse,
  EngineOptions,
  KatexErrorCode,
} from "./types.js";

export * from "./types.js";

/** Where {@link init} takes the `.wasm` from. */
export type InitSource =
  URL | string | Response | BufferSource | WebAssembly.Module;

/** Why a call failed. */
export class KatexError extends Error {
  readonly code: KatexErrorCode;

  constructor(code: KatexErrorCode, message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = "KatexError";
    this.code = code;
  }
}

/** An engine. Every method is synchronous and throws {@link KatexError}. */
export interface KatexEngine {
  complete(request: CompleteRequest): CompletionResponse;
  analyze(request: AnalyzeRequest): AnalysisReport;
  check(request: CheckRequest): CheckResult;
  /** Frees the Rust engine; later calls throw "disposed". */
  dispose(): void;
}

let ready = false;
let pending: Promise<void> | undefined;
/** Set by the first trap; the module is not used after it. */
let crash: { cause: unknown } | undefined;
/** The engines not yet disposed, held weakly so that they can be collected. */
const live = new Set<WeakRef<WasmEngine>>();
/**
 * The engines that were alive at a trap. Held here so that the glue's finalizer
 * does not free them.
 */
const abandoned: WasmEngine[] = [];

function loadError(beside: boolean, cause: unknown): KatexError {
  const hint = beside
    ? " from beside the glue (in Node, use initNode() from the ./node subpath)"
    : "";
  return new KatexError(
    "notInitialized",
    `could not load the .wasm${hint}: ${String(cause)}`,
    { cause },
  );
}

/**
 * Loads the engine. Idempotent; concurrent calls share one promise; a failure
 * is not cached. With no argument it fetches the `.wasm` beside the glue, which
 * works in browsers and bundlers but not in Node.
 */
export function init(
  source?: InitSource | Promise<InitSource>,
): Promise<void> {
  if (ready || pending !== undefined) {
    // An argument that is not used must not become an unhandled rejection.
    if (source instanceof Promise) source.catch(() => undefined);
    return pending ?? Promise.resolve();
  }
  pending = initGlue(
    source === undefined ? undefined : { module_or_path: source },
  ).then(
    () => {
      ready = true;
      pending = undefined;
    },
    (cause: unknown) => {
      pending = undefined;
      throw loadError(source === undefined, cause);
    },
  );
  return pending;
}

/**
 * Loads the engine from bytes or a compiled module, for workers and tests that
 * already hold them. Does nothing once loaded.
 *
 * @throws {KatexError} "notInitialized" if the module cannot be instantiated,
 * or while {@link init} is still loading.
 */
export function initSync(module: BufferSource | WebAssembly.Module): void {
  if (ready) return;
  if (pending !== undefined) {
    // When that load finished it would replace the instance under the engines.
    throw new KatexError(
      "notInitialized",
      "init() is still loading; await it instead of calling initSync()",
    );
  }
  try {
    initGlueSync({ module });
  } catch (cause) {
    throw loadError(false, cause);
  }
  ready = true;
}

function assertUsable(): void {
  if (crash !== undefined) {
    throw new KatexError(
      "crashed",
      "the engine crashed earlier; load the page or process again",
      { cause: crash.cause },
    );
  }
  if (!ready) {
    throw new KatexError("notInitialized", "call init() or initNode() first");
  }
}

function notAnObject(what: string): KatexError {
  return new KatexError("invalidRequest", `${what} must be an object`);
}

/**
 * Refuses an array where an object belongs, which Rust would read field by
 * field. One lone surrogate becomes one U+FFFD, so that positions keep their
 * place.
 */
function replacer(key: string, value: unknown): unknown {
  if (Array.isArray(value)) {
    if (key === "selection") throw notAnObject("selection");
    if (key === "macros" && value.some(Array.isArray)) {
      throw notAnObject("each macro");
    }
  }
  return typeof value === "string"
    ? value.replace(/\p{Surrogate}/gu, "\uFFFD")
    : value;
}

/** The JSON of a caller's value. Runs outside {@link guard}: wasm is not at fault. */
function encode(value: unknown): string {
  let json: string | undefined;
  try {
    // `undefined`, a function or a symbol give no string.
    json = JSON.stringify(value, replacer) as string | undefined;
  } catch (cause) {
    if (cause instanceof KatexError) throw cause;
    throw new KatexError(
      "invalidRequest",
      `the request cannot be written as JSON: ${String(cause)}`,
      { cause },
    );
  }
  if (json === undefined) {
    throw new KatexError("invalidRequest", "the request is not a JSON value");
  }
  if (!json.startsWith("{")) throw notAnObject("a request or the options");
  return json;
}

/**
 * The error of the Rust side, which it throws as `{"code","message"}`, or
 * `undefined` for anything else.
 */
function refusal(thrown: unknown): KatexError | undefined {
  if (typeof thrown !== "string") return undefined;
  let body: { code?: unknown; message?: unknown } | null;
  try {
    body = JSON.parse(thrown) as typeof body;
  } catch {
    return undefined;
  }
  const { code, message } = body ?? {};
  if (code !== "invalidMacro" && code !== "invalidRequest") return undefined;
  return new KatexError(code, String(message));
}

/**
 * Runs one wasm call, and nothing else. What it throws is a refusal from Rust
 * or else a trap, after which the module's memory cannot be trusted.
 */
function guard<T>(call: () => T): T {
  try {
    return call();
  } catch (thrown) {
    const refused = refusal(thrown);
    if (refused !== undefined) throw refused;
    crash = { cause: thrown };
    for (const ref of live) {
      const engine = ref.deref();
      if (engine !== undefined) abandoned.push(engine);
    }
    live.clear();
    throw new KatexError("crashed", `the engine crashed: ${String(thrown)}`, {
      cause: thrown,
    });
  }
}

class Engine implements KatexEngine {
  #wasm: WasmEngine | undefined;
  readonly #ref: WeakRef<WasmEngine>;

  constructor(wasm: WasmEngine) {
    this.#wasm = wasm;
    this.#ref = new WeakRef(wasm);
    live.add(this.#ref);
  }

  complete(request: CompleteRequest): CompletionResponse {
    return this.#call(request, (wasm, json) => wasm.complete(json));
  }

  analyze(request: AnalyzeRequest): AnalysisReport {
    return this.#call(request, (wasm, json) => wasm.analyze(json));
  }

  check(request: CheckRequest): CheckResult {
    return this.#call(request, (wasm, json) => wasm.check(json));
  }

  dispose(): void {
    const wasm = this.#wasm;
    if (wasm === undefined) return;
    this.#wasm = undefined;
    // After a trap nothing is freed.
    if (crash !== undefined) return;
    live.delete(this.#ref);
    guard(() => wasm.free());
  }

  #live(): WasmEngine {
    if (this.#wasm === undefined) {
      throw new KatexError("disposed", "the engine was disposed");
    }
    assertUsable();
    return this.#wasm;
  }

  #call<T>(
    request: unknown,
    call: (wasm: WasmEngine, json: string) => string,
  ): T {
    this.#live();
    const json = encode(request);
    // Asked again: a getter of the request may have disposed the engine.
    const wasm = this.#live();
    return JSON.parse(guard(() => call(wasm, json))) as T;
  }
}

/**
 * A new engine. Building one is cheap, so change options by building another
 * and disposing the old one.
 *
 * @throws {KatexError} "notInitialized", "invalidMacro", "invalidRequest" or
 * "crashed".
 */
export function createEngine(options: EngineOptions = {}): KatexEngine {
  assertUsable();
  const json = encode(options);
  return new Engine(guard(() => new WasmEngine(json)));
}

/** The version of KaTeX that the engine's grammar follows. */
export function katexVersion(): string {
  assertUsable();
  return guard(() => glueKatexVersion());
}
