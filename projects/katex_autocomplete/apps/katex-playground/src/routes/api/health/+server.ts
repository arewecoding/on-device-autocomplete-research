import { json } from "@sveltejs/kit";

import { createCompletionService } from "$lib/server/services/completion-service";

const service = createCompletionService();

export const GET = async () => json(service.health());
