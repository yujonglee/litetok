import { createEnv } from '@t3-oss/env-core';
import { env as workerEnv } from 'cloudflare:workers';
import { z } from 'zod';

// bindings.secret() would make optional deployment secrets mandatory.
function optional(name: string) {
  const value: unknown = Reflect.get(workerEnv, name);
  return typeof value === 'string' ? value : undefined;
}

export const env = createEnv({
  server: {
    // The server leaves a provider's passthrough route off when its key is empty.
    OPENAI_API_KEY: z.string().trim().default(''),
    ANTHROPIC_API_KEY: z.string().trim().default(''),
    GEMINI_API_KEY: z.string().trim().default(''),
    MISTRAL_API_KEY: z.string().trim().default(''),
    COHERE_API_KEY: z.string().trim().default(''),
    GROK_API_KEY: z.string().trim().default(''),
  },
  runtimeEnvStrict: {
    OPENAI_API_KEY: workerEnv.OPENAI_API_KEY,
    ANTHROPIC_API_KEY: workerEnv.ANTHROPIC_API_KEY,
    GEMINI_API_KEY: optional('GEMINI_API_KEY'),
    MISTRAL_API_KEY: optional('MISTRAL_API_KEY'),
    COHERE_API_KEY: optional('COHERE_API_KEY'),
    GROK_API_KEY: optional('GROK_API_KEY'),
  },
  emptyStringAsUndefined: true,
});
