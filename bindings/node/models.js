// Custom models. `parseModels` mirrors `definition.rs` in `crates/stopdividingbyfour-providers`, which the
// native addon uses. Both must pass that crate's `tests/custom-models.json`.

import { invalid, isObject, toJson } from './requests.js'

/** The `models` of `new Estimator(options)`, as JSON. */
export function modelsJson(options = {}) {
  if (!isObject(options)) throw invalid('invalid custom models: options must be an object')
  for (const key of Object.keys(options)) {
    if (key !== 'models') throw invalid(`invalid custom models: options.${key} is not a known field`)
  }
  return options.models === undefined ? '[]' : toJson(options.models)
}

// In the order the module lays them out: `Framing`, then its `ToolFraming`.
const FRAMING = ['perMessage', 'perName', 'reply', 'system']
const TOOLS = [
  'present',
  'presentSerial',
  'choiceAny',
  'choiceTool',
  'singleCall',
  'parallelTurn',
  'parallelCall',
  'perInput',
]
const MAX_FRAMING = 65_535
// `ModelId::new`: no whitespace or control characters.
const MODEL_ID = /^[^\0-\x20\x7f-\xa0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+$/

function mustBe(path, expected) {
  return invalid(`invalid custom models: ${path} must be ${expected}`)
}

function entries(value, path) {
  if (!isObject(value)) throw mustBe(path, 'an object')
  return Object.entries(value)
}

function unknown(path, field) {
  return invalid(`invalid custom models: ${path}.${field} is not a known field`)
}

/**
 * Custom models by ID: the index of the base, and `[field, value]` for each framing value given,
 * where `field` counts through `FRAMING` and `TOOLS`.
 * A base is looked up in `known`, models from here, before the built-in ones.
 */
export function parseModels(json, modelIndex, debug, known = new Map()) {
  const given = JSON.parse(json)
  if (!Array.isArray(given)) throw mustBe('models', 'an array')
  const ids = []
  const models = given.map((model, i) => {
    const path = `models[${i}]`
    for (const [field] of entries(model, path)) {
      if (!['id', 'base', 'framing'].includes(field)) throw unknown(path, field)
    }
    const { id, base = id, framing = {} } = model
    if (typeof id !== 'string') throw mustBe(`${path}.id`, 'a string')
    if (typeof base !== 'string') throw mustBe(`${path}.base`, 'a string')
    if (!MODEL_ID.test(id)) throw invalid(`invalid custom model ID ${debug(id)}`)
    const index = known.get(base)?.index ?? modelIndex.get(base)
    if (index === undefined) {
      if (model.base === undefined) {
        throw invalid(
          `invalid custom models: ${path}.base is required, because ${path}.id is not one of the request models`,
        )
      }
      throw invalid(`${debug(base)} is not a built-in model that custom model ${debug(id)} can use as its base`)
    }
    const values = [...(known.get(base)?.values ?? [])]
    const read = (object, at, fields, offset) => {
      for (const [field, value] of entries(object, at)) {
        if (offset === 0 && field === 'tools') {
          read(value, `${at}.tools`, TOOLS, FRAMING.length)
          continue
        }
        const slot = fields.indexOf(field)
        if (slot < 0) throw unknown(at, field)
        if (!Number.isInteger(value) || value < 0 || value > MAX_FRAMING) {
          throw mustBe(`${at}.${field}`, `an integer from 0 to ${MAX_FRAMING}`)
        }
        values.push([offset + slot, value])
      }
    }
    read(framing, `${path}.framing`, FRAMING, 0)
    ids.push(id)
    return [id, { index, values }]
  })
  const twice = ids.find((id, i) => ids.indexOf(id) < i)
  if (twice !== undefined) throw invalid(`custom model ${debug(twice)} is defined twice`)
  return new Map(models)
}

// Registry files spell fields in snake case. A name that is not stays unknown.
function camelCase(value) {
  if (!isObject(value)) return value
  const camel = (key) => (/[A-Z]/.test(key) ? `${key}?` : key.replace(/_[a-z]/g, ([, letter]) => letter.toUpperCase()))
  return Object.fromEntries(Object.entries(value).map(([key, entry]) => [camel(key), camelCase(entry)]))
}

/**
 * The version and the models of a registry file, as `Registry::from_json` reads them. `framing`
 * takes the index of a built-in model and returns its values, in the order of the fields.
 */
export function parseRegistry(json, modelIndex, debug, framing) {
  let file
  try {
    file = JSON.parse(json)
  } catch (error) {
    throw invalid(`invalid registry: ${error.message}`)
  }
  const { version, models: given } = isObject(file) ? file : {}
  if (!Number.isInteger(version) || version < 1 || version > 0xffff_ffff || !Array.isArray(given)) {
    throw invalid('invalid registry: expected a version and a list of models')
  }
  const models = new Map()
  for (const model of given) {
    let parsed
    try {
      parsed = parseModels(JSON.stringify([camelCase(model)]), modelIndex, debug)
    } catch {
      // This release cannot estimate the model.
      continue
    }
    for (const [id, custom] of parsed) {
      // The built-in model is the same, and may be calibrated.
      const built = modelIndex.get(id) === custom.index ? framing(custom.index) : undefined
      const unchanged = built !== undefined && custom.values.every(([field, value]) => built[field] === value)
      if (!unchanged && !models.has(id)) models.set(id, custom)
    }
  }
  return { version, models }
}

export const FRAMING_FIELDS = FRAMING.length + TOOLS.length
