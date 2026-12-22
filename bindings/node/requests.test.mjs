import assert from 'node:assert/strict'
import { test } from 'node:test'
import * as wasm from 'stopdividingbyfour'
import * as native from 'stopdividingbyfour/node'

const claude = 'claude-sonnet-5-5'
const gpt = 'gpt-4o'
// The first bytes of a 1x1 PNG, through its dimensions.
const png = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ'
const dataUrl = `data:image/png;base64,${png}`
const user = (content) => [{ role: 'user', content }]
const schema = { type: 'object', properties: { zip: { type: 'string' }, area: { maximum: 1.5 } } }

const counted = {
  'one user message': ['estimateMessages', { model: claude, messages: user('Hello, Claude') }],
  'empty message': ['estimateMessages', { model: claude, messages: user('') }],
  'message and an empty block': [
    'estimateMessages',
    {
      model: claude,
      messages: user([
        { type: 'text', text: 'Hi' },
        { type: 'text', text: '' },
      ]),
    },
  ],
  'thinking setting': ['estimateMessages', { model: claude, thinking: { type: 'adaptive' }, messages: user('Hi') }],
  'full messages body': [
    'estimateMessages',
    {
      model: claude,
      max_tokens: 1024,
      system: [{ type: 'text', text: 'Be brief.', cache_control: { type: 'ephemeral' } }],
      tools: [{ name: 'look', input_schema: schema }],
      messages: [
        ...user([
          { type: 'image', source: { type: 'base64', media_type: 'image/png', data: png } },
          { type: 'text', text: 'What is this? 이건 뭐야 🐾' },
        ]),
        {
          role: 'assistant',
          content: [
            { type: 'thinking', thinking: 'Hm.', signature: 's' },
            { type: 'tool_use', id: 't', name: 'look', input: { z: 1, a: ['"\n\u0001'] } },
          ],
        },
        ...user([{ type: 'tool_result', tool_use_id: 't', content: [{ type: 'text', text: 'A dot' }] }]),
      ],
    },
  ],
  'messages with a tokenizer model': ['estimateMessages', { model: gpt, system: 'Hi', messages: user('there') }],
  'full chat body': [
    'estimateChatCompletions',
    {
      model: gpt,
      tools: [{ type: 'function', function: { name: 'look', parameters: schema } }],
      messages: [
        { role: 'developer', content: 'Be brief.' },
        { role: 'user', name: 'ana', content: [{ type: 'image_url', image_url: { url: dataUrl, detail: 'low' } }] },
        {
          role: 'assistant',
          content: null,
          refusal: null,
          tool_calls: [
            { id: 'a', type: 'function', function: { name: 'look', arguments: '{"at": 1}' } },
            { id: 'b', type: 'custom', custom: { name: 'run', input: 'ls' } },
          ],
        },
        { role: 'tool', tool_call_id: 'a', content: 'A dot' },
      ],
    },
  ],
  'chat with a request model': ['estimateChatCompletions', { model: claude, messages: user('Hello, Claude') }],
  'empty chat': ['estimateChatCompletions', { model: gpt, messages: [] }],
  'undefined and lone surrogates': [
    'estimateChatCompletions',
    { model: gpt, tools: undefined, messages: user('a\ud800b "\\ud800"') },
  ],
  'string input': ['estimateResponses', { model: gpt, instructions: 'Be brief.', input: 'Hi there' }],
  'full responses body': [
    'estimateResponses',
    {
      model: gpt,
      tools: [{ type: 'function', name: 'look', parameters: schema }],
      input: [
        ...user([
          { type: 'input_text', text: 'What is this?' },
          { type: 'input_image', image_url: dataUrl, detail: 'high' },
        ]),
        { type: 'function_call', call_id: 'a', name: 'look', arguments: '{}' },
        { type: 'function_call_output', call_id: 'a', output: [{ type: 'input_text', text: 'A dot' }] },
        { type: 'message', role: 'assistant', content: [{ type: 'output_text', text: 'A dot.' }] },
      ],
    },
  ],
}

const url = 'https://example.com/a.png'
const rejected = {
  'image url': [
    'estimateMessages',
    { model: claude, messages: user([{ type: 'image', source: { type: 'url', url } }]) },
    /^messages\[0\]\.content\[0\]: /,
  ],
  document: ['estimateMessages', { model: claude, messages: user([{ type: 'document' }]) }, /^messages\[0\]/],
  'invalid base64': [
    'estimateChatCompletions',
    { model: gpt, messages: user([{ type: 'image_url', image_url: { url: 'data:image/png;base64,?' } }]) },
    /not valid base64$/,
  ],
  'truncated image': [
    'estimateChatCompletions',
    { model: gpt, messages: user([{ type: 'image_url', image_url: { url: 'data:image/png;base64,iVBORw0KGgo=' } }]) },
    /truncated$/,
  ],
  audio: ['estimateChatCompletions', { model: gpt, messages: user([{ type: 'input_audio' }]) }, /duration/],
  'unknown detail': [
    'estimateResponses',
    { model: gpt, input: user([{ type: 'input_image', image_url: dataUrl, detail: 'original' }]) },
    /detail/,
  ],
  'stored response': ['estimateResponses', { model: gpt, previous_response_id: 'r' }, /^previous_response_id: /],
  'mcp server': [
    'estimateResponses',
    { model: gpt, input: 'Hi', tools: [{ type: 'mcp', server_label: 's' }] },
    /^tools\[0\]: /,
  ],
  'unknown item': ['estimateResponses', { model: gpt, input: [{ type: 'reasoning' }] }, /^input\[0\]: /],
  'unknown model': ['estimateResponses', { model: 'nope', input: 'Hi' }, /^unknown model/],
  'model without a tokenizer': ['estimateResponses', { model: 'gemini-2.5-flash', input: 'Hi' }, /text token counting$/],
}

for (const [name, [method, body]] of Object.entries(counted)) {
  test(`wasm and node count alike: ${name}`, () => {
    const estimate = native[method](body)
    assert.equal(estimate.total, estimate.text + estimate.image + estimate.audio + estimate.overhead)
    assert.deepEqual(wasm[method](body), estimate)
  })
}

for (const [name, [method, body, pattern]] of Object.entries(rejected)) {
  test(`wasm and node reject alike: ${name}`, () => {
    const [a, b] = [wasm, native].map((api) => {
      try {
        return api[method](body)
      } catch ({ code, message }) {
        return { code, message }
      }
    })
    assert.match(b.message, pattern)
    assert.deepEqual(a, b)
  })
}

test('malformed bodies carry InvalidArg', () => {
  const calls = [
    ['estimateMessages', undefined],
    ['estimateMessages', null],
    ['estimateMessages', 'Hi'],
    ['estimateMessages', { messages: [] }],
    ['estimateMessages', { model: claude }],
    ['estimateMessages', { model: claude, messages: [{ role: 'user' }] }],
    ['estimateChatCompletions', { model: gpt, messages: user([{ type: 'text' }]) }],
    ['estimateChatCompletions', { model: gpt, messages: [{ role: 'assistant', tool_calls: [{ type: 'function' }] }] }],
    ['estimateResponses', { model: gpt, input: [{ content: 'Hi' }] }],
    ['estimateResponses', { model: gpt, input: 1 }],
  ]
  for (const api of [wasm, native]) {
    for (const [method, body] of calls) {
      assert.throws(() => api[method](body), { code: 'InvalidArg', message: /^invalid request body: / })
    }
  }
})

test('one Claude message is the calibrated estimate', () => {
  for (const api of [wasm, native]) {
    const { total, calibrated } = api.estimateMessages({ model: claude, messages: user('Hello, Claude') })
    assert.equal(total, api.estimateSingleUser(claude, 'Hello, Claude'))
    assert.equal(calibrated, true)
  }
})

test('Claude models that share a tokenizer share the estimate, uncalibrated', () => {
  for (const api of [wasm, native]) {
    const estimate = (model) => api.estimateMessages({ model, messages: user('Hello, Claude') })
    assert.ok(api.requestModels().includes('claude-opus-5-5'))
    for (const model of api.requestModels()) {
      assert.deepEqual(estimate(model), { ...estimate(claude), calibrated: model === claude }, model)
    }
  }
})
