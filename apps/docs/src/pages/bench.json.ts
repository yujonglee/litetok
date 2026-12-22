import snapshot from '../../data/bench.json';

export const prerender = true;

export function GET() {
  return new Response(JSON.stringify(snapshot), { headers: { 'Content-Type': 'application/json' } });
}
