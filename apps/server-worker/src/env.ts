import { createEnv } from '@t3-oss/env-core';
import { env as workerEnv } from 'cloudflare:workers';
import { z } from 'zod';

export const env = createEnv({
  server: {
    // The server leaves a provider's passthrough route off when its key is empty.
    OPENAI_API_KEY: z.string().trim().default(''),
    ANTHROPIC_API_KEY: z.string().trim().default(''),
  },
  runtimeEnvStrict: {
    OPENAI_API_KEY: workerEnv.OPENAI_API_KEY,
    ANTHROPIC_API_KEY: workerEnv.ANTHROPIC_API_KEY,
  },
  emptyStringAsUndefined: true,
});
