import type { APIRoute } from 'astro';
import { renderNotebook } from '../lib/notebook-template';

export const GET: APIRoute = (context) => renderNotebook(context);
