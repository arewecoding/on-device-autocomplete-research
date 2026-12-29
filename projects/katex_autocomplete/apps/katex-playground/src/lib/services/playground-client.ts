import type {
  PlaygroundHealthResponse,
  PlaygroundInspectRequest,
  PlaygroundInspectResponse
} from "$lib/contracts";

export type PlaygroundClient = {
  loadHealth(): Promise<PlaygroundHealthResponse>;
  inspect(request: PlaygroundInspectRequest): Promise<PlaygroundInspectResponse>;
};

export const createPlaygroundClient = (
  fetcher: typeof fetch = fetch
): PlaygroundClient => ({
  async loadHealth() {
    const response = await fetcher("/api/health");

    if (!response.ok) {
      throw new Error("Failed to load playground health.");
    }

    return (await response.json()) as PlaygroundHealthResponse;
  },

  async inspect(request) {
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
      throw new Error("error" in payload ? payload.error : "Inspection failed.");
    }

    return payload;
  }
});
