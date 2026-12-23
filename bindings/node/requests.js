export function invalid(message) {
  return Object.assign(new Error(message), { code: 'InvalidArg' })
}

export const isObject = (value) => typeof value === 'object' && value !== null && !Array.isArray(value)

/** Serialize lone surrogates in both keys and values as U+FFFD, like UTF-8 text input. */
export function toJson(body) {
  const json = JSON.stringify(body)
  if (json === undefined) throw invalid('invalid request body: expected an object')
  if (!/\\ud[89a-f]/.test(json)) return json
  // JSON.stringify escapes only unpaired surrogates. Consume escaped backslashes
  // in pairs so a literal "\\ud800" survives unchanged.
  return json.replace(/\\\\|\\ud[89a-f][\da-f]{2}/g, (escape) => (escape.length === 2 ? escape : '\ufffd'))
}
