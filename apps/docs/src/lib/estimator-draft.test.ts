import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { beforeEach, test } from 'node:test';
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

test('editing a share replaces its ID with a reloadable draft and keeps section history', (t) => {
  const saved = { text: 'original', model: 'gpt-5', exactTokens: 12 };
  const link = new URL('https://example.org/?ref=test&state=' + crypto.randomUUID() + '#try');
  const browser = Object.assign(new EventTarget(), {
    location: link,
    history: {
      state: { existing: true },
      replaceState(state: { existing: boolean }, _title: string, url: URL) {
        assert.equal(state.existing, true);
        this.state = state;
        browser.location = url;
      },
    },
  });
  Object.assign(globalThis, {
    window: browser,
    document: { getElementById: () => ({ textContent: JSON.stringify(saved) }) },
  });
  const unsubscribe = subscribeEstimatorDraft(() => {});
  t.after(() => {
    unsubscribe();
    Reflect.deleteProperty(globalThis, 'window');
    Reflect.deleteProperty(globalThis, 'document');
  });
  function navigate(url: URL, state = { existing: true }) {
    browser.location = url;
    browser.history.state = state;
    browser.dispatchEvent(new Event('popstate'));
  }

  navigate(link);
  assert.equal(getEstimatorDraft().exactTokens, 12);
  setShareDialogOpen(true);
  setShareDialogOpen(false);
  setEstimatorText(saved.text);
  assert.equal(browser.location, link);
  const edited = 'a+b & #?=\nこんにちは';
  setEstimatorText(edited);
  assert.deepEqual(Object.fromEntries(browser.location.searchParams), { ref: 'test', model: 'gpt-5', text: edited });
  assert.equal(browser.location.hash, '#try');
  assert.equal(getEstimatorDraft().exactTokens, undefined);
  const editedLink = new URL('#why', browser.location);
  navigate(link);
  assert.equal(getEstimatorDraft().exactTokens, 12);
  setEstimatorModel('gpt-4o');
  assert.deepEqual(Object.fromEntries(browser.location.searchParams), {
    ref: 'test',
    model: 'gpt-4o',
    text: 'original',
  });
  assert.equal(getEstimatorDraft().exactTokens, undefined);
  navigate(editedLink);
  assert.equal(getEstimatorDraft().text, edited);
  assert.equal(getEstimatorDraft().model, 'gpt-5');
  setEstimatorText('');
  assert.equal(browser.location.searchParams.get('text'), '');
  assert.equal(browser.location.hash, '#why');
  const clearedLink = browser.location;
  navigate(link);
  const longText = 'あ'.repeat(3000);
  setEstimatorText(longText.slice(1));
  // Simulate a browser dropping a history write while the URL stays identical.
  t.mock.timers.enable({ apis: ['setTimeout'] });
  t.mock.method(browser.history, 'replaceState', () => {}, { times: 1 });
  setEstimatorText(longText);
  t.mock.timers.tick(1000);
  assert.deepEqual(browser.history.state, { existing: true, estimatorDraft: { text: longText, model: 'gpt-5' } });
  setEstimatorModel('gpt-4o');
  assert.equal(browser.location.search, '?ref=test');
  assert.equal(getEstimatorDraft().exceedsUrlLimit, true);
  const longEntry = { url: browser.location, state: browser.history.state };
  navigate(link);
  assert.equal(getEstimatorDraft().text, saved.text);
  navigate(longEntry.url, longEntry.state);
  assert.equal(getEstimatorDraft().text, longText);
  assert.equal(getEstimatorDraft().model, 'gpt-4o');
  assert.equal(getEstimatorDraft().exceedsUrlLimit, true);
  setEstimatorText('short');
  assert.deepEqual(browser.history.state, { existing: true });
  navigate(clearedLink);
  assert.equal(getEstimatorDraft().text, '');
});

test('validateShareText rejects empty and oversized text', () => {
  assert.equal(validateShareText('hello'), undefined);
  assert.equal(validateShareText('   '), 'Enter text to share.');
  assert.equal(validateShareText('a'.repeat(MAX_TEXT_BYTES + 1)), 'Keep shared text under 32 KiB.');
});
