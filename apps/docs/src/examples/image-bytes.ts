import { imageDimensions, Model } from 'stopdividingbyfour';

const png = Uint8Array.from(
  atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='),
  (char) => char.charCodeAt(0),
);

const { width, height, format } = imageDimensions(png);
console.log(width, height, format);
console.log(new Model('gpt-4o').countImageBytes(png));
