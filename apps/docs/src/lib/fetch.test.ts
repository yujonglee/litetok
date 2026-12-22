import assert from 'node:assert/strict';
import { test } from 'node:test';
import { estimateMessages, requestModels, TextTokenizer } from 'stopdividingbyfour/wasm';
import { fetch } from './fetch.ts';

const claude = 'https://api.anthropic.com/v1/messages/count_tokens';
const openai = 'https://api.openai.com/v1/responses/input_tokens';
const text = 'Summarize this paragraph.';
const lone = [{ role: 'user', content: text }];
const [firstModel] = requestModels();
assert(firstModel, 'expected at least one calibrated request model');
const model = firstModel;

async function post(url: string, body: unknown): Promise<{ readonly status: number; readonly body: unknown }> {
  const response = await fetch(url, { method: 'POST', body: JSON.stringify(body) });
  return { status: response.status, body: await response.json() };
}

test("the Claude endpoint answers with stopdividingbyfour's request estimate for the model", async () => {
  assert.deepEqual(await post(claude, { model, messages: lone }), {
    status: 200,
    body: { input_tokens: estimateMessages({ model, messages: lone }).total },
  });
});

test('the OpenAI endpoint answers a string input and a lone user message alike', async () => {
  const counted = {
    status: 200,
    body: { object: 'response.input_tokens', input_tokens: new TextTokenizer('o200k_base').countEstimate(text) },
  };
  assert.deepEqual(await post(openai, { model: 'any-model', input: text }), counted);
  assert.deepEqual(await post(openai, { model: 'any-model', input: lone }), counted);
});

test('a request stopdividingbyfour cannot estimate is an invalid request, not a count', async () => {
  for (const [url, body] of [
    [claude, { model, input: text }],
    [claude, { model, system: 'Be brief.', messages: lone }],
    [claude, { model, messages: [{ role: 'assistant', content: text }] }],
    [claude, { model, messages: [{ role: 'user', content: [{ type: 'text', text }] }] }],
    [claude, { model: 'no-such-model', messages: lone }],
    [claude, { model: 'gpt-4o', messages: lone }],
    [claude, { messages: lone }],
    [openai, { model: 'any-model', messages: lone }],
    [openai, { model: 'any-model', instructions: 'Be brief.', input: text }],
    [openai, { model: 'any-model', input: [...lone, ...lone] }],
  ] as const) {
    const response = await post(url, body);
    const { error } = response.body as { readonly error?: { readonly type?: unknown; readonly message?: unknown } };
    assert.equal(response.status, 400, JSON.stringify(body));
    assert.equal(error?.type, 'invalid_request_error', JSON.stringify(body));
    assert.equal(typeof error?.message, 'string', JSON.stringify(body));
  }
});
