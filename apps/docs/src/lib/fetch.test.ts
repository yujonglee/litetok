import assert from 'node:assert/strict';
import { test } from 'node:test';
import { javascriptKernel } from '@stopdividingbyfour/notebook-core';
import { estimateMessages, estimateResponses, requestModels } from 'stopdividingbyfour/wasm';
import { readNotebook } from '../../plugins/notebook-source.ts';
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

test('the OpenAI endpoint estimates the request for a string or a lone user message', async () => {
  for (const input of [text, lone]) {
    const body = { model: 'gpt-4o', input };
    assert.deepEqual(await post(openai, body), {
      status: 200,
      body: { object: 'response.input_tokens', input_tokens: estimateResponses(body).total },
    });
  }
});

test('the notebook table displays both SDK request totals including framing', async () => {
  const source = readNotebook().match(/^```ts cell id=provider-endpoints-table\r?\n(.*?)^```/ms)?.[1];
  assert(source, 'expected the provider endpoints cell');
  const [output] = await javascriptKernel({ fetch })(source);

  const claudeModel = 'claude-sonnet-5-5';
  const openaiModel = 'gpt-6.3-astra';
  const messages = estimateMessages({ model: claudeModel, messages: lone });
  const responses = estimateResponses({ model: openaiModel, input: text });
  assert.partialDeepStrictEqual(output, {
    kind: 'display',
    display: {
      type: 'table',
      rows: [
        ['POST /v1/messages/count_tokens', claudeModel, String(messages.total)],
        ['POST /v1/responses/input_tokens', openaiModel, String(responses.total)],
      ],
    },
  });
});

test('the notebook delegates model selection and fallback to the SDK', async () => {
  for (const id of ['no-such-model', 'gpt-4o']) {
    const messages = { model: id, messages: lone };
    const responses = { model: id, input: text };
    assert.deepEqual(await post(claude, messages), {
      status: 200,
      body: { input_tokens: estimateMessages(messages).total },
    });
    assert.deepEqual(await post(openai, responses), {
      status: 200,
      body: { object: 'response.input_tokens', input_tokens: estimateResponses(responses).total },
    });
  }
});

test('invalid IDs and unsupported notebook request shapes return errors', async () => {
  for (const [url, body] of [
    [claude, { model, input: text }],
    [claude, { model, system: 'Be brief.', messages: lone }],
    [claude, { model, messages: [{ role: 'assistant', content: text }] }],
    [claude, { model, messages: [{ role: 'user', content: [{ type: 'text', text }] }] }],
    [claude, { model: 'invalid id', messages: lone }],
    [claude, { messages: lone }],
    [openai, { model: 'invalid id', input: text }],
    [openai, { model: 'gpt-4o', messages: lone }],
    [openai, { model: 'gpt-4o', instructions: 'Be brief.', input: text }],
    [openai, { model: 'gpt-4o', input: [...lone, ...lone] }],
  ] as const) {
    const response = await post(url, body);
    const { error } = response.body as { readonly error?: { readonly type?: unknown; readonly message?: unknown } };
    assert.equal(response.status, 400, JSON.stringify(body));
    assert.equal(error?.type, 'invalid_request_error', JSON.stringify(body));
    assert.equal(typeof error?.message, 'string', JSON.stringify(body));
  }
});
