import { hash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { parse } from 'smol-toml';

const root = new URL('../../../', import.meta.url);
const read = (path: string) => readFileSync(new URL(path, root), 'utf8');

export function readModel(tokenizer: string) {
  const directory = `crates/stopdividingbyfour-registry/tokenizers/${tokenizer}/generated`;
  const { weights } = parse(read(`${directory}/model.toml`));
  if (!weights || typeof weights !== 'object' || Array.isArray(weights)) throw new Error('Missing model weights');
  const weightCount = Object.keys(weights).length;
  const weightsSha256 = hash('sha256', JSON.stringify(weights));
  const report: { corpus: string; fit: { weights: number } } = JSON.parse(read(`${directory}/report.json`));
  if (report.fit.weights !== weightCount) throw new Error(`Weight count mismatch for ${tokenizer}`);
  return { report, inputs: { weightCount, weightsSha256, corpusSha256: report.corpus } };
}

interface Package {
  name: string;
  version: string;
  source?: string;
  dependencies?: string[];
}

// Cargo qualifies a dependency with its version when multiple releases are locked.
function dependencies(path: string, parent: string) {
  const packages = parse(read(path)).package as unknown as Package[];
  const deps = packages.find((pkg) => pkg.name === parent)?.dependencies;
  return (name: string) => {
    const spec = deps?.find((dep) => dep.split(' ')[0] === name);
    const [, version, source] = spec?.split(' ') ?? [];
    const pkg = packages.find(
      (p) => p.name === name && (!version || version === p.version) && (!source || source === `(${p.source})`),
    );
    if (!spec || !pkg) throw new Error(`Missing ${parent} dependency ${name} in ${path}`);
    return { version: pkg.version, ...(name === 'gigatoken' && { source: pkg.source }) };
  };
}

export function engineVersions() {
  const bench = dependencies('Cargo.lock', 'stopdividingbyfour-bench');
  const nightly = dependencies(
    'crates/stopdividingbyfour-bench/gigatoken/Cargo.lock',
    'stopdividingbyfour-bench-gigatoken',
  );
  return {
    stopdividingbyfour: bench('stopdividingbyfour'),
    tokenizers: bench('tokenizers'),
    tokie: bench('tokie'),
    gigatoken: nightly('gigatoken'),
  };
}

export function benchmarkInputs() {
  return {
    bench: { ...readModel('llama3').inputs, versions: engineVersions() },
    microbench: readModel('o200k_base').inputs,
  };
}
