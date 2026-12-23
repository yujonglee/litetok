import { z } from 'astro/zod';
import { parse } from 'smol-toml';
import { estimateMessages } from 'stopdividingbyfour/wasm';

const families = import.meta.glob<string>(
  '../../../../crates/stopdividingbyfour-registry/families/{bpe/mistral-large-4,bpe/o200k_base,unknown/gemini}.toml',
  { eager: true, query: '?raw', import: 'default' },
);

const tokens = z.number().int().nonnegative();
const family = z.object({
  count_api: z.array(
    z.object({
      provider: z.enum(['openai', 'gemini', 'mistral']),
      models: z.array(z.string()),
      single_message_overhead: z.record(z.string(), tokens).optional(),
      gemini_framing: z.object({ first_user: tokens }).optional(),
    }),
  ),
});
const apis = Object.values(families).flatMap((source) => family.parse(parse(source)).count_api);
const providers = { openai: 'OpenAI', gemini: 'Google', mistral: 'Mistral' };

// Read the hosted count for one user turn. Gemini includes request-wide framing in its first turn.
function singleUser(model: string) {
  const api = apis.find((api) => api.models.includes(model));
  if (!api) throw new Error(`Missing count API for ${model}`);
  const overhead = api.single_message_overhead?.[model] ?? api.gemini_framing?.first_user;
  if (overhead === undefined) throw new Error(`Missing single-user framing for ${model}`);
  return { provider: providers[api.provider], model, overhead };
}

// Claude's request estimator already includes its framing.
const claude = 'claude-sonnet-5-5';
const { overhead } = estimateMessages({ model: claude, messages: [{ role: 'user', content: 'Hello' }] });

export const framing = [
  singleUser('gemini-3.8-flash'),
  singleUser('gpt-6.3-astra'),
  { provider: 'Anthropic', model: claude, overhead },
  singleUser('mistral-large-4'),
  singleUser('gemini-4-carbon'),
];
