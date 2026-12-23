import { createContext } from 'astro/middleware';
import { beforeEach, expect, it, vi } from 'vitest';
import { POST } from '../src/pages/api/shares/og.png';

const { limit, socialImage } = vi.hoisted(() => ({ limit: vi.fn(), socialImage: vi.fn() }));
vi.mock('cloudflare:workers', () => ({ env: { SHARE_PREVIEWS: { limit } } }));
vi.mock('../src/lib/model-estimates', () => ({ tokenizerForModel: () => 'o200k_base' }));
vi.mock('../src/lib/social-image', () => ({ socialImage }));

function previewContext() {
  const request = new Request('https://example.com/api/shares/og.png', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ text: 'hello', model: 'gpt-5', exactTokens: 1 }),
  });
  return createContext({ request, defaultLocale: 'en', clientAddress: '192.0.2.1' });
}

beforeEach(() => {
  vi.clearAllMocks();
});

it('rejects a rate-limited preview before reading the draft or rendering an image', async () => {
  limit.mockResolvedValueOnce({ success: false });
  const context = previewContext();
  const response = await POST(context);

  expect(limit).toHaveBeenCalledWith({ key: context.clientAddress });
  expect(response.status).toBe(429);
  expect(response.headers.get('cache-control')).toBe('no-store');
  expect(context.request.bodyUsed).toBe(false);
  expect(socialImage).not.toHaveBeenCalled();
});

it('renders an allowed preview with the supplied exact count', async () => {
  limit.mockResolvedValueOnce({ success: true });
  const image = new Response(null, { headers: { 'Content-Type': 'image/png' } });
  socialImage.mockResolvedValueOnce(image);
  const context = previewContext();

  expect(await POST(context)).toBe(image);
  expect(socialImage).toHaveBeenCalledWith(
    context.url,
    expect.objectContaining({ text: 'hello', model: 'gpt-5', exactTokens: 1 }),
    { draft: true },
  );
});
