/** Fails a `collectSceneMutation` callback with `message`, as a mutation that throws does. */
export function rejectWith(message: string): never {
  throw new Error(message)
}
