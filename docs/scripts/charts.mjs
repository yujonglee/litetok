import { spawn } from 'node:child_process';
import { access, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { delimiter, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const rootDir = fileURLToPath(new URL('../..', import.meta.url));
const distDir = fileURLToPath(new URL('../dist', import.meta.url));
const assetsDir = join(rootDir, 'assets');
const manifestPath = join(distDir, 'charts.json');

const MIME_TYPES = {
  '.css': 'text/css; charset=utf-8',
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.wasm': 'application/wasm',
  '.woff2': 'font/woff2',
};

const CHROME_CANDIDATES = [
  process.env.CHROME,
  process.env.CHROMIUM_PATH,
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/Applications/Chromium.app/Contents/MacOS/Chromium',
  '/usr/bin/google-chrome',
  '/usr/bin/google-chrome-stable',
  '/usr/bin/chromium',
  '/usr/bin/chromium-browser',
  ...(process.platform === 'win32'
    ? [
        process.env.PROGRAMFILES && join(process.env.PROGRAMFILES, 'Google', 'Chrome', 'Application', 'chrome.exe'),
        process.env['PROGRAMFILES(X86)'] &&
          join(process.env['PROGRAMFILES(X86)'], 'Google', 'Chrome', 'Application', 'chrome.exe'),
        process.env.LOCALAPPDATA && join(process.env.LOCALAPPDATA, 'Google', 'Chrome', 'Application', 'chrome.exe'),
      ]
    : []),
].filter(Boolean);

const CHROME_NAMES =
  process.platform === 'win32'
    ? ['chrome.exe', 'chromium.exe']
    : ['google-chrome', 'google-chrome-stable', 'chromium', 'chromium-browser'];

async function findChrome() {
  for (const candidate of CHROME_CANDIDATES) {
    try {
      await access(candidate);
      return candidate;
    } catch {}
  }
  const pathDirs = (process.env.PATH ?? '').split(delimiter).filter(Boolean);
  for (const name of CHROME_NAMES) {
    for (const dir of pathDirs) {
      const candidate = join(dir, name);
      try {
        await access(candidate);
        return candidate;
      } catch {}
    }
  }
  throw new Error('Could not find Chrome or Chromium. Install Chrome or set CHROME=/path/to/chrome.');
}

async function startStaticServer(dir) {
  const server = createServer(async (req, res) => {
    const pathname = new URL(req.url ?? '/', 'http://127.0.0.1').pathname;
    const relative = pathname.replace(/^\/+/, '');
    let target = resolve(dir, relative);
    if (!target.startsWith(resolve(dir))) {
      res.writeHead(403).end();
      return;
    }
    try {
      if (pathname.endsWith('/')) target = join(target, 'index.html');
      const body = await readFile(target);
      res.writeHead(200, { 'content-type': MIME_TYPES[extname(target)] ?? 'application/octet-stream' });
      res.end(body);
    } catch {
      try {
        const body = await readFile(join(target, 'index.html'));
        res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
        res.end(body);
      } catch {
        res.writeHead(404).end();
      }
    }
  });
  await new Promise((resolveListen, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', resolveListen);
  });
  const address = server.address();
  if (!address || typeof address === 'string') throw new Error('Failed to bind static docs server.');
  return { server, baseUrl: `http://127.0.0.1:${address.port}` };
}

async function launchChrome(chromePath, userDataDir) {
  const child = spawn(
    chromePath,
    [
      '--headless=new',
      '--no-sandbox',
      '--disable-gpu',
      '--disable-dev-shm-usage',
      '--hide-scrollbars',
      '--remote-debugging-port=0',
      `--user-data-dir=${userDataDir}`,
      '--window-size=1024,900',
      'about:blank',
    ],
    { stdio: ['ignore', 'ignore', 'pipe'] },
  );

  const debuggingPort = await new Promise((resolvePort, reject) => {
    let stderr = '';
    const onData = (chunk) => {
      stderr += chunk.toString('utf8');
      const match = stderr.match(/DevTools listening on ws:\/\/127\.0\.0\.1:(\d+)\//);
      if (match) {
        child.stderr.off('data', onData);
        resolvePort(Number(match[1]));
      }
    };
    child.stderr.on('data', onData);
    child.once('error', reject);
    child.once('exit', (code) => reject(new Error(`Chrome exited early (${code}): ${stderr}`)));
  });

  const targets = await fetch(`http://127.0.0.1:${debuggingPort}/json/list`).then((r) => r.json());
  const page = targets.find((target) => target.type === 'page' && target.webSocketDebuggerUrl);
  if (!page) throw new Error('No DevTools page target available.');
  return { child, wsUrl: page.webSocketDebuggerUrl };
}

async function connectCdp(wsUrl) {
  const ws = new WebSocket(wsUrl);
  await new Promise((resolveOpen, reject) => {
    ws.addEventListener('open', resolveOpen, { once: true });
    ws.addEventListener('error', reject, { once: true });
  });

  let nextId = 0;
  const pending = new Map();
  const listeners = new Map();

  ws.addEventListener('message', (event) => {
    const message = JSON.parse(String(event.data));
    if (message.id !== undefined) {
      const entry = pending.get(message.id);
      if (!entry) return;
      pending.delete(message.id);
      if (message.error) entry.reject(new Error(`${entry.method}: ${message.error.message}`));
      else entry.resolve(message.result);
      return;
    }
    const handlers = listeners.get(message.method);
    if (handlers) {
      for (const handler of handlers) handler(message.params);
    }
  });

  const send = (method, params = {}) =>
    new Promise((resolveCall, rejectCall) => {
      const id = ++nextId;
      pending.set(id, { resolve: resolveCall, reject: rejectCall, method });
      ws.send(JSON.stringify({ id, method, params }));
    });

  const once = (method) =>
    new Promise((resolveEvent) => {
      const handlers = listeners.get(method) ?? new Set();
      const handler = (params) => {
        handlers.delete(handler);
        resolveEvent(params);
      };
      handlers.add(handler);
      listeners.set(method, handlers);
    });

  const evaluate = async (expression) => {
    const result = await send('Runtime.evaluate', {
      expression,
      awaitPromise: true,
      returnByValue: true,
    });
    if (result.exceptionDetails) {
      throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
    }
    return result.result.value;
  };

  return { send, once, evaluate, close: () => ws.close() };
}

async function generateCharts() {
  try {
    await access(join(distDir, 'index.html'));
  } catch {
    throw new Error('Missing docs/dist/index.html. Run `pnpm nx run litetok-docs:build` first.');
  }

  const chromePath = await findChrome();
  const userDataDir = await mkdtemp(join(tmpdir(), 'litetok-charts-chrome-'));
  const { server, baseUrl } = await startStaticServer(distDir);
  let child;
  let cdp;

  try {
    const launched = await launchChrome(chromePath, userDataDir);
    child = launched.child;
    cdp = await connectCdp(launched.wsUrl);

    await cdp.send('Page.enable');
    await cdp.send('Runtime.enable');
    await cdp.send('Emulation.setDeviceMetricsOverride', {
      width: 1024,
      height: 900,
      deviceScaleFactor: 2,
      mobile: false,
    });

    const loaded = cdp.once('Page.loadEventFired');
    await cdp.send('Page.navigate', { url: `${baseUrl}/` });
    await loaded;

    // Wait for fonts, scroll every section and chart figure into view so lazy islands
    // and IntersectionObserver-gated Recharts plots mount and finish rendering.
    await cdp.evaluate(`(async () => {
      await document.fonts.ready;

      const deadline = Date.now() + 30_000;
      let expectedCharts = 0;
      while (Date.now() < deadline) {
        const sections = [...document.querySelectorAll('section[id]')];
        for (const section of sections) {
          section.scrollIntoView({ block: 'center' });
          await new Promise((r) => requestAnimationFrame(r));
        }

        const figures = [...document.querySelectorAll('figure[data-slot="chart-output"]')];
        expectedCharts = Math.max(expectedCharts, figures.length);
        let readyCount = 0;
        for (const fig of figures) {
          const svg = fig.querySelector('svg.recharts-surface');
          const rect = svg?.getBoundingClientRect();
          if (rect && rect.width > 100 && rect.height > 100) {
            readyCount += 1;
          } else {
            fig.scrollIntoView({ block: 'center' });
            await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          }
        }
        if (figures.length > 0 && readyCount === figures.length) break;
        await new Promise((r) => setTimeout(r, 150));
      }

      window.scrollTo(0, 0);
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));

      const figures = [...document.querySelectorAll('figure[data-slot="chart-output"]')];
      if (figures.length === 0) throw new Error('No chart-output figures found on the notebook page.');
      for (const fig of figures) {
        const svg = fig.querySelector('svg.recharts-surface');
        const rect = svg?.getBoundingClientRect();
        if (!rect || rect.width <= 100 || rect.height <= 100) {
          throw new Error(\`Timed out waiting for Recharts SVG surface to render in #\${fig.closest('section[id]')?.id ?? 'unknown'}.\`);
        }
      }

      // Switch charts to static export mode (color swatches instead of checkboxes,
      // no scale toggle pills) and hide collapsed exact-value tables.
      document.documentElement.dataset.export = 'static';
      const style = document.createElement('style');
      style.textContent = \`
        figure[data-slot="chart-output"] [data-slot="table-output"] {
          display: none !important;
        }
      \`;
      document.head.appendChild(style);
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    })()`);

    await mkdir(assetsDir, { recursive: true });

    const charts = await cdp.evaluate(`(() => {
      const seen = new Map();
      return [...document.querySelectorAll('figure[data-slot="chart-output"]')].map((fig, index) => {
        const sectionId = fig.closest('section[id]')?.id || \`chart-\${index + 1}\`;
        const count = (seen.get(sectionId) ?? 0) + 1;
        seen.set(sectionId, count);
        const id = count === 1 ? sectionId : \`\${sectionId}-\${count}\`;
        const title = fig.querySelector('figcaption')?.textContent?.trim() || id;
        return { index, id, sectionId, title };
      });
    })()`);

    const padding = 12;
    for (const theme of ['light', 'dark']) {
      await cdp.evaluate(`(async () => {
        window.theme.setTheme(${JSON.stringify(theme)});
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      })()`);

      for (const chart of charts) {
        const box = await cdp.evaluate(`(async () => {
          const fig = document.querySelectorAll('figure[data-slot="chart-output"]')[${chart.index}];
          fig.scrollIntoView({ block: 'center', inline: 'nearest' });
          await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
          const rect = fig.getBoundingClientRect();
          return { x: rect.left, y: rect.top, width: rect.width, height: rect.height };
        })()`);

        const { data } = await cdp.send('Page.captureScreenshot', {
          format: 'png',
          fromSurface: true,
          clip: {
            x: Math.max(0, box.x - padding),
            y: Math.max(0, box.y - padding),
            width: box.width + padding * 2,
            height: box.height + padding * 2,
            scale: 1,
          },
        });
        const outFile = join(assetsDir, `${chart.id}-${theme}.png`);
        await writeFile(outFile, Buffer.from(data, 'base64'));
      }
    }

    const manifest = charts.map(({ id, sectionId, title }) => ({
      id,
      sectionId,
      title,
      light: `assets/${id}-light.png`,
      dark: `assets/${id}-dark.png`,
    }));
    await writeFile(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);
    console.log(`Generated ${charts.length * 2} chart assets in assets/`);
  } finally {
    cdp?.close();
    if (child && child.exitCode === null) {
      const exited = new Promise((resolveExit) => child.once('exit', resolveExit));
      child.kill();
      await Promise.race([exited, new Promise((r) => setTimeout(r, 2000))]);
    }
    await new Promise((resolveClose) => server.close(resolveClose));
    await rm(userDataDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 }).catch(() => {});
  }
}

await generateCharts();
