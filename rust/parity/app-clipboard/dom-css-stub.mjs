export class CodeTooLargeError extends Error {
  constructor(message = 'The code paste is too large') {
    super(message)
    this.name = 'CodeTooLargeError'
  }
}
