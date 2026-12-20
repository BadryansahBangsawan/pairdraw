// The default code builder of `paste/code.ts` in the parity driver: a scripted builder set per
// call op, so a paste through the desktop clipboard path uses the same layers as the Rust seam.
let current = async () => {
  throw new Error('the browser code builder is not available in the parity driver')
}

export function setCodeBuilder(builder) {
  current = builder
}

export async function buildCodeLayers(code, tokens, kind) {
  return current(code, tokens, kind)
}
