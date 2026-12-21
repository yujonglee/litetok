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
