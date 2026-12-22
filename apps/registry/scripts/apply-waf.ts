import { z } from 'zod';
import { domain, snapshotPath, zone } from '../config.ts';

const rule = {
  ref: 'registry_downloads',
  description: 'Rate limit registry snapshot downloads per IP',
  expression: `http.host eq "${domain}" and http.request.uri.path strict wildcard "${snapshotPath}/*.json"`,
  action: 'block',
  enabled: true,
  ratelimit: {
    characteristics: ['cf.colo.id', 'ip.src'],
    period: 10,
    requests_per_period: 100,
    mitigation_timeout: 10,
  },
};

const token = process.env.CLOUDFLARE_API_TOKEN;
if (!token) throw new Error('Set CLOUDFLARE_API_TOKEN to apply the registry rate limit');

async function request(path: string, method = 'GET', body?: unknown): Promise<unknown> {
  const response = await fetch(`https://api.cloudflare.com/client/v4/zones${path}`, {
    method,
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
  if (method === 'GET' && response.status === 404 && path.endsWith('/entrypoint')) return null;
  const data = z
    .object({ success: z.boolean(), result: z.unknown().optional(), errors: z.unknown().optional() })
    .parse(await response.json());
  if (!response.ok || !data.success) throw new Error(`${method} ${path}: ${JSON.stringify(data.errors)}`);
  return data.result;
}

const [site] = z.tuple([z.object({ id: z.string(), name: z.literal(zone) })]).parse(await request(`?name=${zone}`));
const phase = 'http_ratelimit';
const base = `/${site.id}/rulesets`;
const entry = z
  .object({ id: z.string(), rules: z.array(z.object({ id: z.string(), ref: z.string() })).default([]) })
  .nullable()
  .parse(await request(`${base}/phases/${phase}/entrypoint`));

// Replacing a phase entry point would delete any other rules in the zone.
if (!entry) {
  await request(base, 'POST', { name: 'Default', kind: 'zone', phase, rules: [rule] });
} else {
  const path = `${base}/${entry.id}/rules`;
  const existing = entry.rules.find((item) => item.ref === rule.ref);
  if (existing) await request(`${path}/${existing.id}`, 'PATCH', rule);
  else await request(path, 'POST', rule);
}
console.log(`Applied ${rule.ref} to ${domain}`);
