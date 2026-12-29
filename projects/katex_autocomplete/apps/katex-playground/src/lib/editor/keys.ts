/**
 * What a key does, and when the completion list is open.
 *
 * @module
 */
import type { Edit, Span } from "./edits";
import { hasPreviousStop, type SnippetSession } from "./snippet-session";

/** The parts of a `KeyboardEvent` that matter. */
export interface KeyInput {
  readonly key: string;
  readonly shiftKey: boolean;
  readonly ctrlKey: boolean;
  readonly altKey: boolean;
  readonly metaKey: boolean;
  readonly isComposing: boolean;
  /** 229 marks a key that an input method took. */
  readonly keyCode?: number;
}

/** The part of a completion response that the list depends on. */
export interface ListResponse {
  readonly candidates: readonly { readonly edit: Edit }[];
}

export interface ListState {
  readonly open: boolean;
  /** The highlighted row. */
  readonly active: number;
  /** Whether the arrows moved in this list, which lets Enter accept. */
  readonly navigated: boolean;
}

export const CLOSED_LIST: ListState = {
  open: false,
  active: 0,
  navigated: false
};

/**
 * Why the list is looked at again. "edit" is typing, deleting or the end of a
 * composition; "caret" is a move without an edit; "accept" also covers the
 * input event that the accept itself fires.
 */
export type ListCause = "edit" | "invoke" | "accept" | "dismiss" | "caret";

export const listFor = (
  cause: ListCause,
  value: string,
  response: ListResponse
): ListState => {
  const top = response.candidates[0];

  if (!top || (cause !== "edit" && cause !== "invoke")) {
    return CLOSED_LIST;
  }

  // An exact command returns itself; offering it would swallow Tab for good.
  const { range, newText } = top.edit;

  if (cause === "edit" && value.slice(range.start, range.end) === newText) {
    return CLOSED_LIST;
  }

  return { open: true, active: 0, navigated: false };
};

export interface EditorSnapshot {
  readonly value: string;
  readonly selection: Span;
}

/** Sorts a DOM event by what differs; "none" needs no engine call. */
export const classifyChange = (
  previous: EditorSnapshot,
  next: EditorSnapshot
): "edit" | "caret" | "none" => {
  if (previous.value !== next.value) {
    return "edit";
  }

  return previous.selection.start === next.selection.start &&
    previous.selection.end === next.selection.end
    ? "none"
    : "caret";
};

export interface KeyContext {
  readonly list: ListState;
  readonly candidateCount: number;
  /** The response's `preselect`. */
  readonly preselect: boolean;
  /** Whether the response has a `close`. */
  readonly hasClose: boolean;
  readonly session: SnippetSession | null;
}

/** Every action but "default" calls `preventDefault()`. */
export type KeyAction =
  | { readonly type: "default" }
  | { readonly type: "move"; readonly list: ListState }
  | { readonly type: "accept"; readonly index: number }
  | { readonly type: "dismissList" }
  | { readonly type: "endSession" }
  | { readonly type: "nextStop" }
  | { readonly type: "previousStop" }
  | { readonly type: "invoke" }
  | { readonly type: "applyCloser" };

const DEFAULT_ACTION: KeyAction = { type: "default" };

export const decideKey = (input: KeyInput, context: KeyContext): KeyAction => {
  if (input.isComposing || input.keyCode === 229) {
    return DEFAULT_ACTION;
  }

  // AltGr arrives as Ctrl+Alt, so any Alt or Meta is left alone.
  if (input.altKey || input.metaKey) {
    return DEFAULT_ACTION;
  }

  const { list, candidateCount, session } = context;
  const open = list.open && candidateCount > 0;
  // The response can shrink under an open list, as when a setting changes.
  const row = Math.min(list.active, candidateCount - 1);

  if (input.ctrlKey) {
    if (input.shiftKey) {
      return DEFAULT_ACTION;
    }

    if (input.key === " ") {
      return { type: "invoke" };
    }

    return input.key === "Enter" && context.hasClose
      ? { type: "applyCloser" }
      : DEFAULT_ACTION;
  }

  if (input.key === "Tab") {
    if (input.shiftKey) {
      return session && hasPreviousStop(session)
        ? { type: "previousStop" }
        : DEFAULT_ACTION;
    }

    if (open) {
      return { type: "accept", index: row };
    }

    return session ? { type: "nextStop" } : DEFAULT_ACTION;
  }

  if (input.shiftKey) {
    return DEFAULT_ACTION;
  }

  switch (input.key) {
    case "ArrowDown":
    case "ArrowUp": {
      if (!open) {
        return DEFAULT_ACTION;
      }

      const step = input.key === "ArrowDown" ? 1 : -1;

      return {
        type: "move",
        list: {
          open: true,
          active: (row + step + candidateCount) % candidateCount,
          navigated: true
        }
      };
    }
    case "Enter":
      return open && (context.preselect || list.navigated)
        ? { type: "accept", index: row }
        : DEFAULT_ACTION;
    case "Escape":
      if (open) {
        return { type: "dismissList" };
      }

      return session ? { type: "endSession" } : DEFAULT_ACTION;
    default:
      return DEFAULT_ACTION;
  }
};
