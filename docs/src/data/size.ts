import { fileSize } from '@litetok/notebook-core/format';
import snapshot from '../../data/size.json';

const { litetok, npm, pypi } = snapshot;

export const packageSize = snapshot;

export const timesLitetokNpm = (bytes: number) => `${Math.round(bytes / litetok.npmUnpackedBytes)}×`;

export interface Artifact {
  label: string;
  ecosystem: string;
  bytes: number;
  isLitetok: boolean;
  note: string;
}

export const artifacts: readonly Artifact[] = [
  {
    label: 'litetok · WASM (gzip)',
    ecosystem: 'WASM',
    bytes: litetok.wasmGzipBytes,
    isLitetok: true,
    note: 'gzip level 9',
  },
  {
    label: 'litetok · WASM (raw)',
    ecosystem: 'WASM',
    bytes: litetok.wasmBytes,
    isLitetok: true,
    note: 'binaryen-optimized',
  },
  {
    label: `litetok@${litetok.version} (npm unpacked)`,
    ecosystem: 'npm',
    bytes: litetok.npmUnpackedBytes,
    isLitetok: true,
    note: `${fileSize(litetok.npmTarballBytes)} tarball`,
  },
  {
    label: `litetok · Node native (${litetok.platform})`,
    ecosystem: 'Node',
    bytes: litetok.nativeBytes,
    isLitetok: true,
    note: `${fileSize(litetok.nativeGzipBytes)} gzip`,
  },
  ...npm.map((pkg) => ({
    label: `${pkg.name}@${pkg.version}`,
    ecosystem: 'npm',
    bytes: pkg.unpackedBytes,
    isLitetok: false,
    note: `${timesLitetokNpm(pkg.unpackedBytes)} litetok npm`,
  })),
  ...pypi.map((pkg) => ({
    label: `${pkg.name}@${pkg.version} (PyPI wheel)`,
    ecosystem: 'PyPI',
    bytes: pkg.wheelBytes,
    isLitetok: false,
    note: 'excl. runtime vocab',
  })),
];

export const smallestNpm = npm[0]!;
export const largestNpm = npm.at(-1)!;
