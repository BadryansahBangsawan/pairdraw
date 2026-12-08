/**
 * Yields to the macrotask queue so the browser can process input and paint a frame.
 * Prefers `MessageChannel` over `setTimeout(0)` to avoid HTML5 4 ms nesting clamps and
 * WebKit's 1,000 ms timer clamp on hidden/occluded windows.
 */
export function yieldTask(): Promise<void> {
  if (typeof MessageChannel !== 'undefined') {
    return new Promise((resolve) => {
      const channel = new MessageChannel()
      channel.port1.onmessage = () => {
        channel.port1.close()
        channel.port2.close()
        resolve()
      }
      channel.port2.postMessage(undefined)
    })
  }
  return new Promise((resolve) => {
    setTimeout(resolve, 0)
  })
}
