// Workers import compiled modules because they cannot compile WebAssembly from bytes.
import { create } from './glue.js'
import module from './stopdividingbyfour.wasm'

export default create(new WebAssembly.Instance(module))
