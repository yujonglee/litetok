import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { beforeEach, test, type TestContext } from 'node:test';
import { readCorpusSamples } from '../../plugins/vite/corpus-samples.ts';
import { readEstimatorCatalog } from '../../plugins/vite/estimator-models.ts';
import { DEFAULT_MODEL } from './model-catalog.ts';
import { MAX_TEXT_BYTES } from './shares.ts';

const { samples } = await readCorpusSamples();
const { catalog } = await readEstimatorCatalog();
registerHooks({
  load(url, context, next) {
    if (!url.endsWith('?samples') && !url.endsWith('?estimators')) return next(url, context);
    const data = url.endsWith('?samples') ? samples : catalog;
    return { format: 'module', source: 'export default ' + JSON.stringify(data), shortCircuit: true };
  },
});

const {
  DEFAULT_SAMPLE_TEXT,
  getEstimatorDraft,
  resetEstimatorDraft,
  setEstimatorModel,
  setEstimatorText,
  setShareDialogOpen,
  subscribeEstimatorDraft,
  validateShareText,
} = await import('./estimator-draft.ts');

beforeEach(() => {
  resetEstimatorDraft();
});

test('estimator draft initializes with sample text and default model', () => {
  assert.deepEqual(getEstimatorDraft(), {
    text: DEFAULT_SAMPLE_TEXT,
    model: DEFAULT_MODEL,
    touched: false,
    shareDialogOpen: false,
  });
});

test('updating text marks draft touched and notifies subscribers', () => {
  let notifications = 0;
  const unsubscribe = subscribeEstimatorDraft(() => {
    notifications += 1;
  });

  setEstimatorText('こんにちは');
  assert.equal(notifications, 1);
  assert.equal(getEstimatorDraft().text, 'こんにちは');
  assert.equal(getEstimatorDraft().touched, true);

  // No-op update does not notify
  setEstimatorText('こんにちは');
  assert.equal(notifications, 1);

  setEstimatorModel('gpt-4');
  assert.equal(notifications, 2);
  assert.equal(getEstimatorDraft().model, 'gpt-4');

  setShareDialogOpen(true);
  assert.equal(notifications, 3);
  assert.equal(getEstimatorDraft().shareDialogOpen, true);

  unsubscribe();
  setShareDialogOpen(false);
  assert.equal(notifications, 3);
});

const share = { text: 'original', model: 'gpt-5', exactTokens: 12 };

/** A window showing `share`, whose history `visit` can revisit like Back and Forward do. */
function openShare(t: TestContext) {
  const entry = () => ({ url: browser.location, state: browser.history.state });
  const browser = Object.assign(new EventTarget(), {
    location: new URL('https://example.org/'),
    history: {
      state: null as unknown,
      replaceState(state: unknown, _title: string, url: URL) {
        browser.history.state = state;
        browser.location = url;
      },
    },
  });
  Object.assign(globalThis, {
    window: browser,
    document: { getElementById: () => ({ textContent: JSON.stringify(share) }) },
  });
  const unsubscribe = subscribeEstimatorDraft(() => {});
  t.after(() => {
    unsubscribe();
    Reflect.deleteProperty(globalThis, 'window');
    Reflect.deleteProperty(globalThis, 'document');
  });
  function visit({ url, state }: ReturnType<typeof entry>) {
    browser.location = url;
    browser.history.state = state;
    browser.dispatchEvent(new Event('popstate'));
  }
  const opened = {
    url: new URL(`https://example.org/?ref=test&state=${crypto.randomUUID()}#try`),
    state: { existing: true },
  };
  visit(opened);
  return { browser, entry, visit, opened };
}

function assertDraft(expected: Partial<ReturnType<typeof getEstimatorDraft>>) {
  assert.partialDeepStrictEqual(getEstimatorDraft(), expected);
}

test('a share keeps its URL and exact count until its text or model changes', (t) => {
  const { browser, opened } = openShare(t);
  setShareDialogOpen(true);
  setShareDialogOpen(false);
  setEstimatorText(share.text);
  setEstimatorModel(share.model);
  assertDraft(share);
  assert.equal(browser.location, opened.url);
});

for (const [field, edit, params] of [
  ['text', () => setEstimatorText('edited'), { ref: 'test', model: 'gpt-5', text: 'edited' }],
  ['model', () => setEstimatorModel('gpt-4o'), { ref: 'test', model: 'gpt-4o', text: 'original' }],
] as const) {
  test(`editing the ${field} of a share replaces its ID and clears its exact count`, (t) => {
    const { browser } = openShare(t);
    edit();
    assert.deepEqual(Object.fromEntries(browser.location.searchParams), params);
    assert.equal(browser.location.hash, '#try');
    assertDraft({ text: params.text, model: params.model, exactTokens: undefined });
  });
}

test('Back and Forward restore the share, inline and oversized drafts', (t) => {
  const { browser, entry, visit, opened } = openShare(t);
  setEstimatorText('');
  const cleared = entry();

  visit(opened);
  const text = 'あ'.repeat(3000);
  setEstimatorText(text);
  setEstimatorModel('gpt-4o');
  const oversized = entry();
  assert.equal(browser.location.search, '?ref=test');

  visit(opened);
  assertDraft(share);
  visit(oversized);
  assertDraft({ text, model: 'gpt-4o', exceedsUrlLimit: true });
  visit(cleared);
  assertDraft({ text: '', model: 'gpt-5' });

  visit(oversized);
  setEstimatorText('short');
  assertDraft({ text: 'short', exceedsUrlLimit: false });
  assert.deepEqual(browser.history.state, { existing: true });
});

const throttled = {
  'throws on': () => {
    throw new DOMException('Too many calls', 'SecurityError');
  },
  'silently drops': () => {},
};
for (const [behavior, replaceState] of Object.entries(throttled)) {
  // The second oversized draft has the same URL as the first, so only its history state differs.
  for (const [size, first, second] of [
    ['inline', 'first', 'second'],
    ['oversized', 'あ'.repeat(3000), 'あ'.repeat(3001)],
  ] as const) {
    test(`a browser that ${behavior} a history write gets the latest ${size} draft later`, (t) => {
      t.mock.timers.enable({ apis: ['setTimeout'] });
      const { browser, entry, visit, opened } = openShare(t);
      setEstimatorText(first);
      const write = t.mock.method(browser.history, 'replaceState', replaceState);
      setEstimatorText(second);
      assert.equal(write.mock.callCount(), 1);
      write.mock.restore();
      t.mock.timers.tick(1000);

      const latest = entry();
      visit(opened);
      visit(latest);
      assertDraft({ text: second });
    });
  }
}

test('validateShareText rejects empty and oversized text', () => {
  assert.equal(validateShareText('hello'), undefined);
  assert.equal(validateShareText('   '), 'Enter text to share.');
  assert.equal(validateShareText('a'.repeat(MAX_TEXT_BYTES + 1)), 'Keep shared text under 32 KiB.');
});
