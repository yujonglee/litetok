import { readFile } from 'node:fs/promises';

const aliases = ['md', 'mdx'];

export function rawMdx(file) {
  return {
    name: 'raw-mdx',
    applyToEnvironment: (environment) => environment.name === 'client',
    configureServer(server) {
      const paths = aliases.map((alias) => server.config.base + alias);
      server.middlewares.use(async (req, res, next) => {
        if (!['GET', 'HEAD'].includes(req.method) || !paths.includes(req.url.split('?')[0])) {
          return next();
        }
        try {
          const source = await readFile(file);
          res.setHeader('Content-Type', 'text/markdown; charset=utf-8');
          res.end(source);
        } catch (error) {
          next(error);
        }
      });
    },
    async generateBundle() {
      const source = await readFile(file);
      for (const fileName of aliases) {
        this.emitFile({ type: 'asset', fileName, source });
      }
    },
  };
}
