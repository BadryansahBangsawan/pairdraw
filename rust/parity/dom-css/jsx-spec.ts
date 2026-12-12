/** The one way a transport JSX spec that is not `{tag, props}` fails in the wrapper driver. */
export function invalidSpec(): never {
  throw new Error('Unported: invalid JSX input spec')
}
