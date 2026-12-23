import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  draftHistoryState,
  draftSearch,
  holdsDraft,
  type DraftSource,
  MAX_URL_LENGTH,
  readDraft,
  type SavedDraft,
} from './draft-url.ts';

const defaults = { text: 'sample', model: 'gpt-5' };
const isKnownModel = (model: string) => ['gpt-5', 'gpt-4o'].includes(model);
const shared = (draft: object) => JSON.stringify({ text: 'saved', model: 'gpt-5', exactTokens: 12, ...draft });
const local = (draft: object) => ({ estimatorDraft: { text: 'long', model: 'gpt-4o', ...draft } });

const reads: [name: string, source: DraftSource, draft: SavedDraft | undefined][] = [
  ['no draft', { search: '' }, undefined],
  ['unrelated parameters', { search: '?ref=test' }, undefined],
  ['text and model', { search: '?model=gpt-4o&text=a%2Bb+c' }, { text: 'a+b c', model: 'gpt-4o' }],
  ['text only', { search: '?text=hi' }, { text: 'hi', model: 'gpt-5' }],
  ['model only', { search: '?model=gpt-4o' }, { text: 'sample', model: 'gpt-4o' }],
  ['cleared text', { search: '?text=' }, { text: '', model: 'gpt-5' }],
  ['an unknown model', { search: '?model=nope&text=hi' }, undefined],
  ['repeated text', { search: '?text=a&text=b' }, undefined],
  ['repeated models', { search: '?model=gpt-5&model=gpt-4o' }, undefined],
  ['a share', { search: '?state=1', shared: shared({}) }, { text: 'saved', model: 'gpt-5', exactTokens: 12 }],
  [
    'a share without an exact count',
    { search: '?state=1', shared: shared({ exactTokens: null }) },
    { text: 'saved', model: 'gpt-5', exactTokens: null },
  ],
  [
    'a share over inline parameters',
    { search: '?state=1&text=hi', shared: shared({}) },
    { text: 'saved', model: 'gpt-5', exactTokens: 12 },
  ],
  ['a share the page did not embed', { search: '?state=1', shared: null }, undefined],
  ['a share with malformed JSON', { search: '?state=1', shared: '{' }, undefined],
  ['a share with an invalid count', { search: '?state=1', shared: shared({ exactTokens: -1 }) }, undefined],
  [
    'an oversized draft',
    { search: '?ref=test', historyState: local({}) },
    { text: 'long', model: 'gpt-4o', exceedsUrlLimit: true },
  ],
  ['an oversized draft for an unknown model', { search: '', historyState: local({ model: 'nope' }) }, undefined],
  ['history state from other code', { search: '', historyState: { existing: true } }, undefined],
  ['the URL over history state', { search: '?text=hi', historyState: local({}) }, { text: 'hi', model: 'gpt-5' }],
];
for (const [name, source, draft] of reads) {
  test(`reads ${name}`, () => assert.deepEqual(readDraft(source, defaults, isKnownModel), draft));
}

const writes: [name: string, href: string, params: Record<string, string>][] = [
  ['adds the draft', 'https://x.dev/', { model: 'gpt-5', text: 'hi' }],
  ['replaces a share ID', 'https://x.dev/?ref=test&state=1#try', { ref: 'test', model: 'gpt-5', text: 'hi' }],
  ['replaces the previous draft', 'https://x.dev/?text=a&text=b&model=gpt-4o', { model: 'gpt-5', text: 'hi' }],
];
for (const [name, href, params] of writes) {
  test(`the query ${name}`, () => {
    const { search, exceedsUrlLimit } = draftSearch(href, { text: 'hi', model: 'gpt-5' });
    assert.deepEqual(Object.fromEntries(new URLSearchParams(search)), params);
    assert.equal(exceedsUrlLimit, false);
  });
}

test('drafts in the query read back unchanged', () => {
  for (const text of ['a+b & #?=\nこんにちは', '', '%20', '👩‍🚀']) {
    const { search } = draftSearch('https://x.dev/?state=1', { text, model: 'gpt-4o' });
    assert.deepEqual(readDraft({ search }, defaults, isKnownModel), { text, model: 'gpt-4o' });
  }
});

test('the query drops a draft once the request URL passes the limit', () => {
  const href = 'https://x.dev/?ref=test&state=1';
  const room = MAX_URL_LENGTH - 'https://x.dev/?ref=test&model=gpt-5&text='.length;
  const search = (length: number, hash = '') => draftSearch(href + hash, { text: 'a'.repeat(length), model: 'gpt-5' });
  assert.equal(search(room).exceedsUrlLimit, false);
  assert.equal(search(room, '#try').exceedsUrlLimit, false, 'browsers do not send the hash');
  assert.deepEqual(search(room + 1), { search: '?ref=test', exceedsUrlLimit: true });
});

const short = { text: 'hi', model: 'gpt-5' };
const long = { text: 'long', model: 'gpt-4o', exceedsUrlLimit: true };
const states: [name: string, state: unknown, draft: SavedDraft, next: unknown][] = [
  ['keeps empty state for a short draft', null, short, null],
  ['keeps other state for a short draft', { existing: true }, short, { existing: true }],
  ['stores an oversized draft', null, long, local({})],
  ['stores an oversized draft beside other state', { existing: true }, long, { existing: true, ...local({}) }],
  ['removes a draft that fits the URL again', { existing: true, ...local({}) }, short, { existing: true }],
];
for (const [name, state, draft, next] of states) {
  test(`history ${name}`, () => {
    assert.deepEqual(draftHistoryState(state, draft), next);
    assert.equal(holdsDraft(next, draft), true);
  });
}

test('history state from before an edit does not hold the edited draft', () => {
  assert.equal(holdsDraft(null, long), false);
  assert.equal(holdsDraft(local({ text: 'older' }), long), false);
  assert.equal(holdsDraft(local({ model: 'gpt-5' }), long), false);
  assert.equal(holdsDraft(local({}), short), false);
});
