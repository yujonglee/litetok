import snapshot from '../../data/microbench.json';

export function GET() {
  return new Response(JSON.stringify(snapshot), { headers: { 'Content-Type': 'application/json' } });
}
