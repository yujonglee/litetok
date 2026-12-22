import type { APIRoute } from 'astro';
import { markdown } from '../../data/api';

export const prerender = true;

export function getStaticPaths() {
  return Object.entries({ ...markdown, ts: markdown.typescript }).map(([language, source]) => ({
    params: { language },
    props: { source },
  }));
}

export const GET: APIRoute = ({ props }) =>
  new Response(props.source, { headers: { 'Content-Type': 'text/markdown; charset=utf-8' } });
