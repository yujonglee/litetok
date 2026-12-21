import source from './_notebook.mdx?raw';

export function GET() {
  return new Response(source, { headers: { 'Content-Type': 'text/markdown; charset=utf-8' } });
}
