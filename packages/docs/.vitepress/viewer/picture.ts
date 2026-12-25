/** The largest side of a PNG a browser's canvas makes everywhere. */
const LARGEST = 8192

function load(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image()
    image.onload = () => resolve(image)
    image.onerror = () => reject(new Error('This picture cannot be drawn'))
    image.src = url
  })
}

/** A picture's size, once the browser has read it. */
export async function sizeOf(url: string): Promise<{ w: number; h: number }> {
  const image = await load(url)
  return { w: image.naturalWidth, h: image.naturalHeight }
}

/** A name every system accepts for a file. */
export function fileName(name: string): string {
  const safe = Array.from(name, (letter) =>
    letter < ' ' || '\\/:*?"<>|'.includes(letter) ? '-' : letter
  ).join('')
  return safe.replace(/^[.\s]+|[.\s]+$/g, '').slice(0, 80) || 'layer'
}

/** Draws the picture at `url` as a PNG, `scale` times its size, and saves it. Frees `url`. */
export async function savePNG(url: string, name: string, scale: number): Promise<void> {
  try {
    const image = await load(url)
    const largest = Math.max(image.naturalWidth, image.naturalHeight) * scale
    const by = largest > LARGEST ? (LARGEST / largest) * scale : scale
    const canvas = document.createElement('canvas')
    canvas.width = Math.max(1, Math.round(image.naturalWidth * by))
    canvas.height = Math.max(1, Math.round(image.naturalHeight * by))
    canvas.getContext('2d')?.drawImage(image, 0, 0, canvas.width, canvas.height)
    const blob = await new Promise<Blob | null>((done) => {
      canvas.toBlob(done, 'image/png')
    })
    if (!blob) return
    const link = document.createElement('a')
    link.href = URL.createObjectURL(blob)
    link.download = `${fileName(name)}.png`
    link.click()
    window.setTimeout(() => URL.revokeObjectURL(link.href), 10_000)
  } finally {
    URL.revokeObjectURL(url)
  }
}
