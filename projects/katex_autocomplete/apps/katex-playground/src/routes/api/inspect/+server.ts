import { json } from "@sveltejs/kit";

import type { PlaygroundInspectRequest } from "$lib/contracts";
import { createCompletionService } from "$lib/server/services/completion-service";

const service = createCompletionService();

export const POST = async ({ request }: { request: Request }) => {
  const payload = (await request.json()) as PlaygroundInspectRequest;

  if (typeof payload.text !== "string") {
    return json({ error: "text must be a string" }, { status: 400 });
  }

  const result = await service.inspect(payload);
  return json(result);
};
