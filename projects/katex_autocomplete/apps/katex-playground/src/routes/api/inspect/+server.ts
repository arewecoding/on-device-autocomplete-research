import { json } from "@sveltejs/kit";

import type { PlaygroundInspectRequest } from "$lib/contracts";
import { createCompletionService } from "$lib/server/services/completion-service";

const service = createCompletionService();

export const POST = async ({ request }: { request: Request }) => {
  let payload: unknown;
  try {
    payload = await request.json();
  } catch {
    return json({ error: "invalid JSON body" }, { status: 400 });
  }

  if (
    payload === null ||
    typeof payload !== "object" ||
    Array.isArray(payload) ||
    typeof (payload as PlaygroundInspectRequest).text !== "string"
  ) {
    return json({ error: "text must be a string" }, { status: 400 });
  }

  const result = await service.inspect(payload as PlaygroundInspectRequest);
  return json(result);
};
