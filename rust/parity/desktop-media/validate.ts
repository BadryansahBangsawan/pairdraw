/**
 * Input-shape validation for the desktop-media parity driver. Every rule mirrors a check in
 * `rust/desktop-media-rs/src/port.rs`: wrong shapes throw `TypeError`; malformed JSON throws
 * `SyntaxError`; a non-object script or unknown op throws `Error`.
 */

type Rec = Record<string, unknown>

function bad(message: string): never {
  throw new TypeError(`invalid script: ${message}`)
}

function isRec(value: unknown): value is Rec {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
}

function reqStr(obj: Rec, key: string): void {
  if (typeof obj[key] !== 'string') bad(`${key} must be a string`)
}

function optStr(obj: Rec, key: string): void {
  if (key in obj && obj[key] !== undefined && typeof obj[key] !== 'string') bad(`${key} must be a string`)
}

function reqBool(obj: Rec, key: string): void {
  if (typeof obj[key] !== 'boolean') bad(`${key} must be a boolean`)
}

function reqNum(obj: Rec, key: string): void {
  if (typeof obj[key] !== 'number') bad(`${key} must be a number`)
}

function optNum(obj: Rec, key: string): void {
  if (key in obj && typeof obj[key] !== 'number') bad(`${key} must be a number`)
}

function reqNullableStr(obj: Rec, key: string): void {
  if (!(key in obj) || (obj[key] !== null && typeof obj[key] !== 'string')) {
    bad(`${key} must be a string or null`)
  }
}


function reqEnum(obj: Rec, key: string, values: string[]): void {
  reqStr(obj, key)
  if (!values.includes(obj[key] as string)) bad(`${key} must be one of ${values.join(', ')}`)
}

function optEnum(obj: Rec, key: string, values: string[]): void {
  if (!(key in obj) || obj[key] === undefined) return
  reqEnum(obj, key, values)
}

function reqStrArr(obj: Rec, key: string): void {
  if (!Array.isArray(obj[key]) || !(obj[key] as unknown[]).every((item) => typeof item === 'string')) {
    bad(`${key} must be an array of strings`)
  }
}

function isB64(value: string): boolean {
  return /^[A-Za-z0-9+/]*={0,2}$/.test(value) && value.length % 4 === 0
}

function reqB64(obj: Rec, key: string): void {
  reqStr(obj, key)
  if (!isB64(obj[key] as string)) bad(`${key} must be base64`)
}

function reqRec(obj: Rec, key: string): Rec {
  const value = obj[key]
  if (!isRec(value)) bad(`${key} must be an object`)
  return value
}

function reqArr(obj: Rec, key: string): unknown[] {
  const value = obj[key]
  if (!Array.isArray(value)) bad(`${key} must be an array`)
  return value
}

export function validateResponses(obj: Rec): void {
  const responses = reqArr(obj, 'responses')
  for (const [index, value] of responses.entries()) {
    if (!isRec(value)) bad(`responses[${index}] must be an object`)
    optEnum(value, 'kind', ['response', 'network', 'timeout'])
    optNum(value, 'status')
    optStr(value, 'url')
    optStr(value, 'statusText')
    if ('headers' in value && value.headers !== undefined) {
      if (!isRec(value.headers)) bad(`responses[${index}].headers must be an object`)
      for (const header of Object.values(value.headers)) {
        if (typeof header !== 'string') bad(`responses[${index}].headers values must be strings`)
      }
    }
    if ('bodyB64' in value && value.bodyB64 !== undefined) {
      reqStr(value, 'bodyB64')
      if (!isB64(value.bodyB64 as string)) bad(`responses[${index}].bodyB64 must be base64`)
    }
  }
}


function validatePreferences(obj: Rec): void {
  const preferences = reqRec(obj, 'preferences')
  optStr(preferences, 'provider')
  optStr(preferences, 'baseUrl')
  optStr(preferences, 'model')
  optStr(preferences, 'backgroundService')
  optStr(preferences, 'vectorizeProvider')
}

function validateCredentials(obj: Rec): void {
  const credentials = reqRec(obj, 'credentials')
  for (const value of Object.values(credentials)) {
    if (value !== null && typeof value !== 'string') bad('credentials values must be strings or null')
  }
}

function validatePrepare(obj: Rec): void {
  const prepare = reqRec(obj, 'prepare')
  reqEnum(prepare, 'decode', ['ok', 'null'])
  reqNum(prepare, 'width')
  reqNum(prepare, 'height')
  reqBool(prepare, 'surfaceNull')
  reqEnum(prepare, 'encoded', ['bytes', 'null', 'empty'])
  reqB64(prepare, 'encodedB64')
}

function validateRequestFields(obj: Rec): void {
  const request = reqRec(obj, 'request')
  reqStr(request, 'prompt')
  reqEnum(request, 'orientation', ['square', 'landscape', 'portrait'])
  reqBool(request, 'transparent')
  reqStr(request, 'description')
  reqB64(request, 'bytesB64')
}

function validateOptions(obj: Rec): void {
  const options = reqRec(obj, 'options')
  reqNum(options, 'perPage')
  optNum(options, 'page')
  optEnum(options, 'orientation', ['landscape', 'portrait', 'square'])
  reqNum(options, 'targetDim')
}

function validatePhoto(obj: Rec): void {
  const photo = reqRec(obj, 'photo')
  reqStr(photo, 'sourceId')
  reqStr(photo, 'url')
  reqStr(photo, 'thumbnailURL')
  reqNum(photo, 'width')
  reqNum(photo, 'height')
  reqStr(photo, 'photographer')
  reqStr(photo, 'photographerURL')
  reqStr(photo, 'pageURL')
}

export function validateScript(parsed: Rec): void {
  const op = parsed.op
  if (typeof op !== 'string') bad('op must be a string')
  switch (op) {
    case 'imageAiGenerate':
      reqStr(parsed, 'provider')
      reqStr(parsed, 'baseUrl')
      reqStr(parsed, 'model')
      reqStr(parsed, 'apiKey')
      reqStr(parsed, 'prompt')
      reqEnum(parsed, 'orientation', ['square', 'landscape', 'portrait'])
      reqBool(parsed, 'transparent')
      validateResponses(parsed)
      return
    case 'imageAiEdit':
      reqStr(parsed, 'provider')
      reqStr(parsed, 'baseUrl')
      reqStr(parsed, 'model')
      reqStr(parsed, 'apiKey')
      reqB64(parsed, 'imageB64')
      reqStr(parsed, 'prompt')
      reqBool(parsed, 'transparent')
      validateResponses(parsed)
      return
    case 'imageAiRemoveBg':
      reqStr(parsed, 'apiKey')
      reqB64(parsed, 'imageB64')
      validateResponses(parsed)
      return
    case 'imageAiSvg':
      reqEnum(parsed, 'providerID', ['recraft', 'fal', 'quiver'])
      reqStr(parsed, 'service')
      reqStr(parsed, 'prompt')
      reqStr(parsed, 'apiKey')
      validateResponses(parsed)
      return
    case 'imageAiHelpers': {
      reqStr(parsed, 'redactText')
      reqStr(parsed, 'secret')
      reqB64(parsed, 'rasterB64')
      reqStr(parsed, 'validateBase')
      reqStr(parsed, 'providerId')
      reqStr(parsed, 'description')
      const failure = reqRec(parsed, 'failure')
      reqStr(failure, 'service')
      reqNum(failure, 'status')
      reqStr(failure, 'text')
      reqStr(failure, 'secret')
      const statuses = reqArr(failure, 'authStatuses')
      if (!statuses.every((status) => typeof status === 'number')) bad('failure.authStatuses must be numbers')
      return
    }
    case 'imageAiFailureReason': {
      reqEnum(parsed, 'kind', ['auth', 'timeout', 'request', 'plain', 'type', 'syntax'])
      if (parsed.kind === 'auth') {
        reqStr(parsed, 'service')
        return
      }
      if (parsed.kind === 'timeout') return
      reqStr(parsed, 'message')
      if (parsed.kind === 'request') reqNum(parsed, 'statusCode')
      else optNum(parsed, 'statusCode')
      return
    }
    case 'vectorizeProvider':
      reqEnum(parsed, 'providerID', ['recraft', 'fal', 'quiver'])
      reqB64(parsed, 'pngB64')
      reqStr(parsed, 'apiKey')
      validateResponses(parsed)
      return
    case 'vectorizeHelpers':
      reqStr(parsed, 'extractJson')
      reqEnum(parsed, 'validateProvider', ['recraft', 'fal', 'quiver'])
      reqStr(parsed, 'validateURL')
      return
    case 'vectorizeRequest':
      reqStr(parsed, 'providerID')
      reqNullableStr(parsed, 'key')
      reqB64(parsed, 'pngB64')
      reqEnum(parsed, 'preprocess', ['bytes', 'null'])
      reqB64(parsed, 'preprocessPngB64')
      reqBool(parsed, 'storeCk')
      validateResponses(parsed)
      return
    case 'imageAiRequest':
      reqEnum(parsed, 'action', ['generate', 'remove-background', 'replace-background', 'svg', 'names'])
      validatePreferences(parsed)
      validateCredentials(parsed)
      validatePrepare(parsed)
      validateRequestFields(parsed)
      validateResponses(parsed)
      return
    case 'stockSearch':
      reqEnum(parsed, 'service', ['pexels', 'unsplash'])
      reqStr(parsed, 'key')
      reqEnum(parsed, 'mode', ['search', 'browse'])
      reqStr(parsed, 'query')
      validateOptions(parsed)
      validateResponses(parsed)
      return
    case 'stockCheckKey':
      reqEnum(parsed, 'service', ['pexels', 'unsplash'])
      reqStr(parsed, 'key')
      validateResponses(parsed)
      return
    case 'stockReportUse':
      reqEnum(parsed, 'service', ['pexels', 'unsplash'])
      reqStr(parsed, 'key')
      reqStr(parsed, 'query')
      reqBool(parsed, 'reportMissing')
      validateResponses(parsed)
      return
    case 'photoDownload':
      reqEnum(parsed, 'service', ['pexels', 'unsplash'])
      reqStr(parsed, 'key')
      reqNullableStr(parsed, 'seedQuery')
      validatePhoto(parsed)
      validateResponses(parsed)
      return
    case 'credentials': {
      reqEnum(parsed, 'action', [
        'image-status',
        'image-set',
        'image-resolve',
        'vectorize-status',
        'vectorize-set',
        'vectorize-resolve',
        'refs',
        'key',
        'from-key',
        'ref',
        'validate'
      ])
      const action = parsed.action as string
      if (action.startsWith('image-')) {
        reqStr(parsed, 'id')
        if (action === 'image-set') reqStr(parsed, 'value')
      } else if (action.startsWith('vectorize-')) {
        reqEnum(parsed, 'provider', ['recraft', 'fal', 'quiver'])
        if (action === 'vectorize-set') reqStr(parsed, 'value')
      } else if (action === 'key' || action === 'ref') {
        reqStr(parsed, 'integrationId')
        reqStr(parsed, 'field')
        optStr(parsed, 'profileId')
      } else if (action === 'from-key') {
        reqStr(parsed, 'key')
      } else if (action === 'validate') {
        reqStr(parsed, 'value')
      }
      if ('credentials' in parsed && parsed.credentials !== undefined) {
        if (!isRec(parsed.credentials)) bad('credentials must be an object')
        for (const value of Object.values(parsed.credentials)) {
          if (value !== null && typeof value !== 'string') {
            bad('credentials values must be strings or null')
          }
        }
      }
      return
    }
    case 'preferences':
      validatePreferences(parsed)
      return
    case 'mediaAgent':
      reqEnum(parsed, 'kind', ['image', 'vectorize'])
      reqEnum(parsed, 'action', [
        'generateImage',
        'removeBackground',
        'replaceBackground',
        'generateSVG',
        'vectorize'
      ])
      validatePreferences(parsed)
      validateCredentials(parsed)
      validatePrepare(parsed)
      validateRequestFields(parsed)
      validateResponses(parsed)
      return
    case 'orientationFor':
      reqNum(parsed, 'width')
      reqNum(parsed, 'height')
      return
    case 'imageAiApply': {
      reqEnum(parsed, 'action', ['generated', 'replace', 'toFill', 'placeImage', 'placeSvg'])
      reqStr(parsed, 'nodeType')
      const fills = reqArr(parsed, 'fills')
      for (const [index, fill] of fills.entries()) {
        if (!isRec(fill)) bad(`fills[${index}] must be an object`)
        reqStr(fill, 'type')
        reqBool(fill, 'visible')
        optStr(fill, 'imageHash')
        optStr(fill, 'imageScaleMode')
        if ('opacity' in fill && fill.opacity !== undefined && typeof fill.opacity !== 'number') {
          bad(`fills[${index}].opacity must be a number`)
        }
        if ('color' in fill && fill.color !== undefined) {
          if (!isRec(fill.color)) bad(`fills[${index}].color must be an object`)
          for (const channel of ['r', 'g', 'b', 'a']) {
            if (typeof fill.color[channel] !== 'number') {
              bad(`fills[${index}].color.${channel} must be a number`)
            }
          }
        }
      }
      reqStr(parsed, 'nodeId')
      reqNullableStr(parsed, 'previousHash')
      reqNum(parsed, 'fillIndex')
      reqB64(parsed, 'bytesB64')
      reqStr(parsed, 'label')
      reqStrArr(parsed, 'selectedIds')
      reqStrArr(parsed, 'nextSelection')
      reqStr(parsed, 'name')
      reqStr(parsed, 'svg')
      reqBool(parsed, 'pasteResult')
      return
    }
    default:
      throw new Error(`unknown op: ${op}`)
  }
}
