import { z } from 'astro/zod';
import { parse } from 'smol-toml';
import { estimateMessages, estimateResponses } from 'stopdividingbyfour/wasm';

const sources = import.meta.glob<string>(
  '../../../../crates/stopdividingbyfour-registry/families/unknown/gemini.toml',
  { eager: true, query: '?raw', import: 'default' },
);
const [geminiSource] = Object.values(sources);
if (!geminiSource) throw new Error('Missing Gemini registry data');

const tokens = z.number().int().nonnegative();
const gemini = z
  .object({
    count_api: z.array(
      z.object({
        models: z.array(z.string()),
        gemini_framing: z.object({ first_user: tokens, user_to_model: tokens, model_to_user: tokens }),
      }),
    ),
  })
  .parse(parse(geminiSource));

function turnRule(first: number, assistant: number, user: number) {
  if (first === assistant && first === user) return `${first} per message`;
  return `${first} first user · +${assistant} assistant · +${user} next user`;
}

function geminiRow(model: string) {
  const frame = gemini.count_api.find((api) => api.models.includes(model))?.gemini_framing;
  if (!frame) throw new Error(`Missing Gemini framing for ${model}`);
  const { first_user: first, user_to_model: assistant, model_to_user: user } = frame;
  const pair = assistant + user;
  return {
    model,
    rule: turnRule(first, assistant, user),
    overhead: { 1: first, 3: first + pair, 5: first + 2 * pair },
  };
}

// Only the structural overhead is used. The chart supplies the same text budget for every model.
const messages = ['user', 'assistant', 'user', 'assistant', 'user'].map((role) => ({ role, content: 'x' }));
const claude = 'claude-sonnet-5-5';
const mistral = 'mistral-large-4';
const gpt = 'gpt-6.3-astra';
const claudeCost = (count: number) => estimateMessages({ model: claude, messages: messages.slice(0, count) }).overhead;
const mistralCost = (count: number) => estimateResponses({ model: mistral, input: messages.slice(0, count) }).overhead;
const claudeOverhead = { 1: claudeCost(1), 3: claudeCost(3), 5: claudeCost(5) };
const perMessage = claudeCost(2) - claudeOverhead[1];
const mistralOverhead = { 1: mistralCost(1), 3: mistralCost(3), 5: mistralCost(5) };
const withAssistant = mistralCost(2);

const greeting = { model: 'claude-sonnet-4-6', messages: [{ role: 'user', content: 'Hello, world 7' }] };
const plain = estimateMessages(greeting);
const withTool = estimateMessages({ ...greeting, tools: [{ name: 'f', input_schema: { type: 'object' } }] });
/** Anthropic counted 531 tokens for the request with the tool. */
export const toolExample = {
  message: plain,
  request: withTool,
  definition: withTool.text - plain.text,
  frame: withTool.overhead - plain.overhead,
  counted: 531,
};

export const framing: { model: string; rule: string; overhead: { 1: number; 3?: number; 5?: number } }[] = [
  geminiRow('gemini-3.8-flash'),
  {
    model: gpt,
    rule: 'One user message only',
    overhead: { 1: estimateResponses({ model: gpt, input: 'x' }).overhead },
  },
  {
    model: claude,
    rule: `${claudeOverhead[1] - perMessage} once + ${perMessage} per message`,
    overhead: claudeOverhead,
  },
  {
    model: mistral,
    rule: turnRule(mistralOverhead[1], withAssistant - mistralOverhead[1], mistralOverhead[3] - withAssistant),
    overhead: mistralOverhead,
  },
  geminiRow('gemini-4-carbon'),
];
