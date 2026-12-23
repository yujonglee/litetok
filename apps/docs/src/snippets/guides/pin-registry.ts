import { readFile, writeFile } from 'node:fs/promises';
import { Estimator, Registry } from 'stopdividingbyfour';

// Save once during the build.
const snapshot = await Registry.fetch();
await writeFile('registry.json', snapshot.json);

// Load at startup, even offline.
const registry = Registry.fromJson(await readFile('registry.json', 'utf8'));
const estimator = new Estimator({ registry });
console.log(estimator.registryVersion);
