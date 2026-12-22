import snapshot from '../../data/size.json';

export const packageSize = snapshot;

export const packages = snapshot.packages.map((pkg) => {
  const ecosystem = pkg.ecosystem === 'npm' ? 'npm' : 'PyPI';
  const option = pkg.profile === 'npm_wasm_only' ? ' (--omit=optional)' : '';
  return {
    ...pkg,
    label: `${ecosystem} · ${pkg.name}${option}`,
    isStopDividingByFour: pkg.name === 'stopdividingbyfour',
  };
});
