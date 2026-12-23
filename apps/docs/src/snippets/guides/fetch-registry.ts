import { Estimator } from 'stopdividingbyfour';

const estimator = await Estimator.fetch();
if (estimator.registryError) {
  console.warn('Using bundled data:', estimator.registryError);
}
console.log(estimator.registryVersion);
console.log(estimator.countEstimate('gpt-4o', 'Hello, world!'));
