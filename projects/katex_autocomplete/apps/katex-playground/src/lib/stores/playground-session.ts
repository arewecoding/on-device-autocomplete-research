import { writable } from "svelte/store";

import type {
  PlaygroundHealthResponse,
  PlaygroundInspectRequest,
  PlaygroundInspectResponse
} from "$lib/contracts";

type PlaygroundSessionState = {
  readonly health: PlaygroundHealthResponse | null;
  readonly result: PlaygroundInspectResponse | null;
  readonly pending: boolean;
  readonly error: string | null;
};

const INITIAL_STATE: PlaygroundSessionState = {
  health: null,
  result: null,
  pending: false,
  error: null
};

export const createPlaygroundSessionStore = (
  fetcher: typeof fetch = fetch
) => {
  const { subscribe, set, update } = writable<PlaygroundSessionState>(INITIAL_STATE);

  return {
    subscribe,
    reset() {
      set(INITIAL_STATE);
    },
    async loadHealth() {
      const response = await fetcher("/api/health");
      if (!response.ok) {
        throw new Error("Failed to load playground health.");
      }
      const health = (await response.json()) as PlaygroundHealthResponse;
      update((state) => ({
        ...state,
        health,
        error: null
      }));
      return health;
    },
    async inspect(request: PlaygroundInspectRequest) {
      update((state) => ({
        ...state,
        pending: true,
        error: null
      }));

      try {
        const response = await fetcher("/api/inspect", {
          method: "POST",
          headers: {
            "Content-Type": "application/json"
          },
          body: JSON.stringify(request)
        });
        const payload = (await response.json()) as
          | PlaygroundInspectResponse
          | { error: string };

        if (!response.ok || "error" in payload) {
          throw new Error(
            "error" in payload ? payload.error : "Inspection failed."
          );
        }

        update((state) => ({
          ...state,
          result: payload,
          pending: false,
          error: null
        }));
        return payload;
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        update((state) => ({
          ...state,
          pending: false,
          error: message
        }));
        throw error;
      }
    }
  };
};
