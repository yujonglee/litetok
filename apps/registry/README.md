# Registry

Serves the request models of `crates/stopdividingbyfour-registry` to `Estimator.fetch` in released SDKs, at `https://registry.stopdividingbyfour.com`.

| File                 | Contents                         |
| -------------------- | -------------------------------- |
| `/v1/latest.json`    | the newest version               |
| `/v1/<version>.json` | one version, which never changes |

After changing a model ID or `[mapping.framing]`, write a new version and commit it. The tests fail until you do.

```sh
mise exec -- pnpm nx run @stopdividingbyfour/registry-worker:snapshot
```

A push to main deploys it.

Released SDKs read these files, so `v1` can only change in ways they accept: new versions, new models, and new framing fields. They skip a model with a field they do not know. Serve anything else as `v2` and keep `v1` up.

## Rate limiting

Cloudflare WAF counts requests to `registry.stopdividingbyfour.com/v1/*.json` across all snapshots. Each Cloudflare location allows 100 requests per IP in 10 seconds. Exceeding the limit triggers a 10-second block (HTTP 429).

After editing [the rule](scripts/apply-waf.ts), run the following from the repository root with `CLOUDFLARE_API_TOKEN` scoped to Zone Read and Zone WAF Edit for `stopdividingbyfour.com`. The target updates the `registry_downloads` rule independently of Worker deployments.

```sh
mise exec -- pnpm nx run @stopdividingbyfour/registry-worker:apply-waf
```
