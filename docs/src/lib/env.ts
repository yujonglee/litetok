import { createEnv } from '@t3-oss/env-core';
import { z } from 'zod';

export const env = createEnv({
  clientPrefix: 'PUBLIC_',
  client: {
    PUBLIC_PLAUSIBLE_SCRIPT_URL: z.url({ protocol: /^https$/ }).optional(),
  },
  runtimeEnvStrict: {
    PUBLIC_PLAUSIBLE_SCRIPT_URL: import.meta.env.PUBLIC_PLAUSIBLE_SCRIPT_URL?.trim(),
  },
  emptyStringAsUndefined: true,
});

// Only the Worker can serve first-party routes. Keep custom trackers on their own endpoints.
const script = env.PUBLIC_PLAUSIBLE_SCRIPT_URL;
export const proxyScriptUrl =
  import.meta.env.PROD &&
  new URL(import.meta.env.SITE).origin === __NOTEBOOK_PROJECT__.site &&
  script?.startsWith('https://plausible.io/js/')
    ? script
    : undefined;
