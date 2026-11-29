/**
 * Whether a layer's parent lays it out, which is when Figma offers Ignore auto layout. Absolute
 * position only means something to a child an auto layout would otherwise place.
 */
export function hasAutoLayoutParent(parent: { layoutMode?: string } | undefined): boolean {
  return parent?.layoutMode !== undefined && parent.layoutMode !== 'NONE'
}
