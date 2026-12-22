// OpenAI and Anthropic request bodies, reduced to what is counted. The WebAssembly module has no
// allocator to parse JSON with, so this mirrors `crates/stopdividingbyfour-providers`, which the
// native addon uses. The tests check that both agree.

function invalid(message) {
  return Object.assign(new Error(message), { code: 'InvalidArg' })
}

/**
 * The body as the provider's SDK sends it. A lone surrogate becomes U+FFFD, as it does in text.
 */
export function toJson(body) {
  const json = JSON.stringify(body)
  if (json === undefined) throw invalid('invalid request body: expected an object')
  if (!/\\ud[89a-f]/.test(json)) return json
  const encoder = new TextEncoder()
  const decoder = new TextDecoder('utf-8', { ignoreBOM: true })
  return JSON.stringify(body, (_, value) => (typeof value === 'string' ? decoder.decode(encoder.encode(value)) : value))
}

const isObject = (value) => typeof value === 'object' && value !== null && !Array.isArray(value)

function malformed(path, expected) {
  return invalid(`invalid request body: ${path} must be ${expected}`)
}

function required(object, key, path) {
  if (typeof object[key] !== 'string') throw malformed(path ? `${path}.${key}` : key, 'a string')
  return object[key]
}

function optional(object, key, path) {
  return object[key] == null ? undefined : required(object, key, path)
}

function array(value, path) {
  if (!Array.isArray(value)) throw malformed(path, 'an array')
  return value
}

function objects(value, path) {
  return array(value, path).map((entry, i) => {
    const at = `${path}[${i}]`
    if (!isObject(entry)) throw malformed(at, 'an object')
    return [entry, at]
  })
}

function unsupported(path, reason) {
  return invalid(`${path}: ${reason}`)
}

const IMAGE_NOT_INLINE = 'the size of an image given by URL or file ID is unknown; send it as base64'
const UNKNOWN_PART = 'this content part type cannot be counted'
const DETAILS = ['auto', 'low', 'high']

class ProviderRequest {
  items = []
  defaultSettings = true

  constructor(body, framing) {
    this.model = required(body, 'model')
    this.framing = framing
  }

  system() {
    this.items.push({ kind: 'system' })
  }

  message(role, name) {
    this.items.push({ kind: 'message', role, name })
  }

  text(text) {
    this.items.push({ kind: 'text', text })
  }

  tools(tools, path) {
    if (tools == null) return
    for (const [i, tool] of array(tools, path).entries()) {
      if (tool?.type === 'mcp' || tool?.type === 'mcp_toolset') {
        throw unsupported(`${path}[${i}]`, 'the tools of an MCP server are not in the request')
      }
      this.items.push({ kind: 'tool', text: JSON.stringify(tool) })
    }
  }

  imageBase64(data, detail, path) {
    let binary
    try {
      if (/\s/.test(data)) throw new Error()
      binary = atob(data)
    } catch {
      throw unsupported(path, 'image data is not valid base64')
    }
    // `Uint8Array.from` would first list every byte as a string.
    const bytes = new Uint8Array(binary.length)
    for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i)
    this.items.push({ kind: 'image', bytes, detail, path })
  }

  imageUrl(url, detail = 'auto', path) {
    if (!DETAILS.includes(detail)) throw unsupported(path, 'this image detail is not supported')
    const marker = ';base64,'
    const start = url?.startsWith('data:') ? url.indexOf(marker) : -1
    if (start < 0) throw unsupported(path, IMAGE_NOT_INLINE)
    this.imageBase64(url.slice(start + marker.length), detail, path)
  }

  // A string, or a list of blocks passed one by one to `push`.
  content(content, path, push) {
    if (typeof content === 'string') {
      this.text(content)
    } else {
      for (const [block, at] of objects(content, path)) push(this, block, at)
    }
  }
}

const OPENAI = { perMessage: 3, perName: 1, reply: 3 }
// An approximation, used when the model has no estimator for whole requests.
const ANTHROPIC = { perMessage: 3, perName: 0, reply: 0 }

/** An Anthropic Messages body. */
export function messages(body) {
  const request = new ProviderRequest(body, ANTHROPIC)
  if (body.thinking != null || body.output_config != null) request.defaultSettings = false
  if (body.system != null) {
    request.system()
    request.content(body.system, 'system', messagesBlock)
  }
  request.tools(body.tools, 'tools')
  for (const [message, at] of objects(body.messages, 'messages')) {
    request.message(required(message, 'role', at))
    request.content(message.content, `${at}.content`, messagesBlock)
  }
  return request
}

function messagesBlock(request, block, path) {
  switch (required(block, 'type', path)) {
    case 'text':
      return request.text(required(block, 'text', path))
    case 'thinking':
      return request.text(required(block, 'thinking', path))
    case 'tool_use':
      request.text(required(block, 'name', path))
      if (block.input != null) request.text(JSON.stringify(block.input))
      return
    case 'tool_result':
      if (block.content != null) request.content(block.content, `${path}.content`, messagesBlock)
      return
    case 'image': {
      const { source } = block
      if (!isObject(source)) throw malformed(`${path}.source`, 'an object')
      if (required(source, 'type', `${path}.source`) !== 'base64') throw unsupported(path, IMAGE_NOT_INLINE)
      return request.imageBase64(required(source, 'data', `${path}.source`), 'auto', path)
    }
    default:
      throw unsupported(path, 'this content block type cannot be counted')
  }
}

/** An OpenAI Chat Completions body. */
export function chatCompletions(body) {
  const request = new ProviderRequest(body, OPENAI)
  request.tools(body.tools, 'tools')
  request.tools(body.functions, 'functions')
  for (const [message, at] of objects(body.messages, 'messages')) {
    if (message.audio != null) throw unsupported(at, 'audio given by ID cannot be counted')
    request.message(required(message, 'role', at), optional(message, 'name', at))
    if (message.content != null) request.content(message.content, `${at}.content`, chatPart)
    const refusal = optional(message, 'refusal', at)
    if (refusal !== undefined) request.text(refusal)
    if (message.function_call != null) call(request, message.function_call, 'arguments', `${at}.function_call`)
    if (message.tool_calls != null) {
      for (const [tool, toolAt] of objects(message.tool_calls, `${at}.tool_calls`)) {
        const type = required(tool, 'type', toolAt)
        if (type === 'function') call(request, tool.function, 'arguments', `${toolAt}.function`)
        else if (type === 'custom') call(request, tool.custom, 'input', `${toolAt}.custom`)
        else throw unsupported(toolAt, 'this tool call type cannot be counted')
      }
    }
  }
  return request
}

function call(request, value, input, path) {
  if (!isObject(value)) throw malformed(path, 'an object')
  request.text(required(value, 'name', path))
  request.text(required(value, input, path))
}

function chatPart(request, part, path) {
  switch (required(part, 'type', path)) {
    case 'text':
      return request.text(required(part, 'text', path))
    case 'refusal':
      return request.text(required(part, 'refusal', path))
    case 'image_url': {
      const at = `${path}.image_url`
      if (!isObject(part.image_url)) throw malformed(at, 'an object')
      return request.imageUrl(required(part.image_url, 'url', at), optional(part.image_url, 'detail', at), path)
    }
    case 'input_audio':
      throw unsupported(path, 'the duration of audio data is unknown')
    default:
      throw unsupported(path, UNKNOWN_PART)
  }
}

/** An OpenAI Responses body. */
export function responses(body) {
  for (const key of ['previous_response_id', 'conversation', 'prompt']) {
    if (body[key] != null) throw unsupported(key, 'content stored by OpenAI cannot be counted')
  }
  const request = new ProviderRequest(body, OPENAI)
  const instructions = optional(body, 'instructions')
  if (instructions !== undefined) {
    request.message('developer')
    request.text(instructions)
  }
  request.tools(body.tools, 'tools')
  if (typeof body.input === 'string') {
    request.message('user')
    request.text(body.input)
  } else if (body.input != null) {
    for (const [item, at] of objects(body.input, 'input')) responsesItem(request, item, at)
  }
  return request
}

function responsesItem(request, item, path) {
  switch (item.type ?? 'message') {
    case 'message':
      request.message(required(item, 'role', path))
      if (item.content != null) request.content(item.content, `${path}.content`, responsesPart)
      return
    case 'function_call':
      request.message('assistant')
      return call(request, item, 'arguments', path)
    case 'custom_tool_call':
      request.message('assistant')
      return call(request, item, 'input', path)
    case 'function_call_output':
    case 'custom_tool_call_output':
      request.message('tool')
      return request.content(item.output, `${path}.output`, responsesPart)
    default:
      throw unsupported(path, 'this input item type cannot be counted')
  }
}

function responsesPart(request, part, path) {
  switch (required(part, 'type', path)) {
    case 'input_text':
    case 'output_text':
    case 'text':
      return request.text(required(part, 'text', path))
    case 'refusal':
      return request.text(required(part, 'refusal', path))
    case 'input_image':
      return request.imageUrl(optional(part, 'image_url', path), optional(part, 'detail', path), path)
    default:
      throw unsupported(path, UNKNOWN_PART)
  }
}
