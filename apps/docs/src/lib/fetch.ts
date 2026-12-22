import { mockFetch, type Handler } from '@stopdividingbyfour/notebook-core';
import { requestModels, TextTokenizer } from 'stopdividingbyfour/wasm';
import { messageTokens } from './estimate-with.ts';

type Fields = Readonly<Record<string, unknown>>;

type Endpoint = {
  readonly field: string;
  readonly text: (value: unknown) => string | undefined;
  readonly count: (model: string, text: string) => number;
  readonly counted: (inputTokens: number) => Fields;
  readonly failed: (message: string) => Fields;
};

function fields(value: unknown): Fields | undefined {
  return typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Fields) : undefined;
}

function loneUserText(messages: unknown): string | undefined {
  if (!Array.isArray(messages) || messages.length !== 1) return undefined;
  const message = fields(messages[0]);
  return message?.role === 'user' && typeof message.content === 'string' ? message.content : undefined;
}

function singleUser(
  body: Fields | undefined,
  { field, text }: Endpoint,
): { readonly model: string; readonly text: string } | undefined {
  if (!body || typeof body.model !== 'string') return undefined;
  if (Object.keys(body).some((key) => key !== 'model' && key !== field)) return undefined;
  const content = text(body[field]);
  return content === undefined ? undefined : { model: body.model, text: content };
}

// The notebook mocks only the single user message shown in the examples.
function countTokens(endpoint: Endpoint): Handler {
  const invalid = (message: string) => Response.json(endpoint.failed(message), { status: 400 });
  return async (request) => {
    const message = singleUser(fields(await request.json().catch(() => undefined)), endpoint);
    if (!message) return invalid(`this notebook counts only 'model' and one user text message in '${endpoint.field}'`);
    try {
      return Response.json(endpoint.counted(endpoint.count(message.model, message.text)));
    } catch (error) {
      return invalid(error instanceof Error ? error.message : String(error));
    }
  };
}

const o200k = new TextTokenizer('o200k_base');

// What cells import as `fetch` from 'notebook': the token counting endpoints of Claude and
// OpenAI, answered with stopdividingbyfour's estimates in place of the providers' counts.
export const fetch = mockFetch({
  'POST https://api.anthropic.com/v1/messages/count_tokens': countTokens({
    field: 'messages',
    text: loneUserText,
    count: (model, text) => {
      if (!requestModels().includes(model)) throw new Error(`Unsupported Claude model: ${model}`);
      return messageTokens(model, text);
    },
    counted: (inputTokens) => ({ input_tokens: inputTokens }),
    failed: (message) => ({ type: 'error', error: { type: 'invalid_request_error', message } }),
  }),
  // stopdividingbyfour has no request estimate for OpenAI models, so this is the text alone under
  // o200k_base, whichever model is named, without the tokens that frame a message.
  'POST https://api.openai.com/v1/responses/input_tokens': countTokens({
    field: 'input',
    text: (input) => (typeof input === 'string' ? input : loneUserText(input)),
    count: (_model, text) => o200k.countEstimate(text),
    counted: (inputTokens) => ({ object: 'response.input_tokens', input_tokens: inputTokens }),
    failed: (message) => ({ error: { message, type: 'invalid_request_error', param: null, code: null } }),
  }),
});
