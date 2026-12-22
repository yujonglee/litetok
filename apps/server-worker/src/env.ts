import { createEnv } from '@t3-oss/env-core';
import { env as workerEnv } from 'cloudflare:workers';
import { z } from 'zod';

export const env = createEnv({
  server: {
    // The server leaves a provider's passthrough route off when its key is empty.
    OPENAI_API_KEY: z.string().trim().default(''),
    ANTHROPIC_API_KEY: z.string().trim().default(''),
    GEMINI_API_KEY: z.string().trim().default(''),
    MISTRAL_API_KEY: z.string().trim().default(''),
    GROK_API_KEY: z.string().trim().default(''),
    HF_TOKEN: z.string().trim().default(''),
  },
  runtimeEnvStrict: {
    OPENAI_API_KEY: workerEnv.OPENAI_API_KEY,
    ANTHROPIC_API_KEY: workerEnv.ANTHROPIC_API_KEY,
    // bindings.secret() would make optional deployment secrets mandatory.
    GEMINI_API_KEY:
      'GEMINI_API_KEY' in workerEnv && typeof workerEnv.GEMINI_API_KEY === 'string'
        ? workerEnv.GEMINI_API_KEY
        : undefined,
    MISTRAL_API_KEY:
      'MISTRAL_API_KEY' in workerEnv && typeof workerEnv.MISTRAL_API_KEY === 'string'
        ? workerEnv.MISTRAL_API_KEY
        : undefined,
    GROK_API_KEY:
      'GROK_API_KEY' in workerEnv && typeof workerEnv.GROK_API_KEY === 'string' ? workerEnv.GROK_API_KEY : undefined,
    HF_TOKEN: 'HF_TOKEN' in workerEnv && typeof workerEnv.HF_TOKEN === 'string' ? workerEnv.HF_TOKEN : undefined,
  },
  emptyStringAsUndefined: true,
});
