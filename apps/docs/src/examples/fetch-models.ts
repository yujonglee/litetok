import { Estimator } from 'stopdividingbyfour';

const estimator = await Estimator.fetch();

if (estimator.registryError) {
  console.warn(`Using the built-in data: ${estimator.registryError}`);
}
console.log(estimator.registryVersion);
