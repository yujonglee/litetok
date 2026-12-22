import type { ImageCounter, Model, PrefixEstimate, TextTokenizer, imageDimensions } from 'stopdividingbyfour'

declare const tokenizer: TextTokenizer
export const _estimateText: number = tokenizer.countEstimate('hello')
export const _estimateBytes: number = tokenizer.countEstimate(new Uint8Array([104, 105]))
export const _prefix: PrefixEstimate = tokenizer.prefix()

declare const model: Model
export const _imgTokens: number = model.countImage(1024, 1024, 'high')
export const _audTokens: number = model.countAudio(1000)

declare const image: ImageCounter
declare const sniff: typeof imageDimensions
const png = new Uint8Array()
export const _imageBytes = [image.countBytes(png), model.countImageBytes(png), sniff(png).width]
// @ts-expect-error Image data is bytes only.
image.countBytes('image')
// @ts-expect-error Image data is bytes only.
model.countImageBytes('image')
// @ts-expect-error Image data is bytes only.
sniff('image')
