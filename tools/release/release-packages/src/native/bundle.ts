import { join } from 'node:path'

import { msiVersion, plainVersion } from '#release/version'

import { desktopProduct, mcpProgramName, type DesktopTarget } from './catalog.ts'
import type { UpdaterFeed } from './updater.ts'

/**
 * Tauri's bundler looks here for the program to pack, and writes the bundles below. The native app
 * is no Tauri app; it goes through that bundler (`tauri bundle`) because the bundler made the
 * packages of 0.22.5, and only a package with the same product codes, install folder, uninstall
 * entry and package name replaces an installed one.
 */
export function bundlerDirectory(root: string, target: DesktopTarget): string {
  return join(root, 'desktop', 'target', target, 'release')
}

/**
 * Where the bundler takes the programs it packs beside the app's own, from the folder of
 * `desktop/tauri.conf.json`: it adds `-<target>` to each name to find the file, and drops it in the
 * package. It signs them on macOS with the app.
 */
export const SIDECARS = 'binaries'

/** Files beside `desktop/tauri.conf.json` are named from there. */
const LINUX_PACKAGING = '../rust/desktop/packaging/linux'

/**
 * What the app loads while it runs, as far as the dependencies of the web-based app (WebKitGTK and
 * GTK) bring it: its updater installs this package over it with `dpkg -i` or `rpm -U`, which fetch
 * nothing.
 */
const DEB_DEPENDS = ['libegl1', 'libx11-6', 'libx11-xcb1', 'libxcursor1', 'libxi6', 'libxrandr2']
const RPM_DEPENDS = [
  'libEGL.so.1()(64bit)',
  'libX11.so.6()(64bit)',
  'libX11-xcb.so.1()(64bit)',
  'libXcursor.so.1()(64bit)',
  'libXi.so.6()(64bit)',
  'libXrandr.so.2()(64bit)'
]

/**
 * What those dependencies do not bring, so the package carries it (`rust/desktop/src/xkb.rs` uses
 * it on a system without its own). `libxkbcommon` comes along because `libxkbcommon-x11` has to be
 * of the same version.
 */
export const FALLBACK_LIBRARIES = ['libxkbcommon.so.0', 'libxkbcommon-x11.so.0', 'libxcb-xkb.so.1']
/** The Debian packages whose licence texts go with them. */
export const FALLBACK_OWNERS = ['libxkbcommon0', 'libxcb-xkb1']
/** Where `program.ts` puts both, from beside `desktop/tauri.conf.json`. */
export const FALLBACK_FOLDER = 'target/fallback'

function fallbackFiles(program: string): Record<string, string> {
  return Object.fromEntries([
    ...FALLBACK_LIBRARIES.map((name) => [
      `/usr/lib/${program}/fallback/${name}`,
      `${FALLBACK_FOLDER}/${name}`
    ]),
    ...FALLBACK_OWNERS.map((owner) => [
      `/usr/share/doc/${program}/fallback/${owner}.copyright`,
      `${FALLBACK_FOLDER}/${owner}.copyright`
    ])
  ])
}

const RECOMMENDS = ['xdg-desktop-portal', 'xdg-utils']
/** File dialogs: apt installs one with the recommendations, and the app starts without. */
const DIALOGS = 'xdg-desktop-portal-gtk | xdg-desktop-portal-backend | zenity'
/** Where the app keeps the keys a person enters. */
const KEYRINGS = 'gnome-keyring | kwalletd6 | kwalletd5'

/** The documents of `desktop/tauri.conf.json` that the native app opens. */
const FILE_ASSOCIATIONS = [
  ['pen', 'Pencil Design File', 'Pencil design file', 'application/x-pencil-pen'],
  ['fig', 'Figma Design File', 'Figma design file', 'application/x-figma'],
  ['jam', 'FigJam Board', 'FigJam board', 'application/x-figjam']
].map(([extension, name, description, mimeType]) => ({
  ext: [extension],
  name,
  description,
  role: 'Editor',
  mimeType,
  rank: 'Alternate'
}))

/**
 * Merged over the web-based app's `desktop/tauri.conf.json`, whose product name, identifier, icons
 * and minimum macOS stay in force for a stable release. `null` takes a value away.
 */
export function bundleConfig(version: string, feed: UpdaterFeed, infoPlist: string) {
  const product = desktopProduct(version)
  // The NSIS installer files a document type under this name alone. A pre-release that shared one
  // with the installed app would open its documents and, when removed, delete the entry.
  const associations = product.dataId
    ? FILE_ASSOCIATIONS.map((type) => ({ ...type, name: `${type.name} (${product.name})` }))
    : FILE_ASSOCIATIONS
  const numeric = msiVersion(version)
  const files = {
    [`/usr/share/mime/packages/${product.identifier}.xml`]: `${LINUX_PACKAGING}/engineer.badry.pairdraw.native.xml`,
    ...fallbackFiles(product.program)
  }

  return {
    productName: product.name,
    identifier: product.identifier,
    mainBinaryName: product.program,
    build: { beforeBuildCommand: null },
    bundle: {
      createUpdaterArtifacts: true,
      externalBin: [`${SIDECARS}/${mcpProgramName(version)}`],
      fileAssociations: associations,
      linux: {
        deb: {
          desktopTemplate: `${LINUX_PACKAGING}/release.desktop`,
          depends: DEB_DEPENDS,
          recommends: ['libvulkan1', 'mesa-vulkan-drivers', DIALOGS, KEYRINGS, ...RECOMMENDS],
          files
        },
        rpm: {
          desktopTemplate: `${LINUX_PACKAGING}/release.desktop`,
          depends: RPM_DEPENDS,
          recommends: ['vulkan-loader', 'mesa-vulkan-drivers', 'gnome-keyring', ...RECOMMENDS],
          files
        },
        appimage: { files: fallbackFiles(product.program) }
      },
      macOS: {
        // Ad-hoc, whatever the tag's own config names; a Developer ID in the
        // APPLE_SIGNING_IDENTITY secret still overrides it.
        signingIdentity: '-',
        // The microphone was for voice calls, which the native app has not.
        entitlements: null,
        bundleVersion: numeric ?? version,
        infoPlist
      },
      windows: {
        // The C++ in the program needs it, and a computer may not have it.
        bundleVCRuntime: true,
        ...(numeric && { wix: { version: numeric } })
      }
    },
    plugins: {
      // The native app does not read `pairdraw://` links.
      'deep-link': null,
      updater: { endpoints: [feed.endpoint], pubkey: feed.pubkey }
    }
  }
}

/**
 * What Tauri's bundler cannot be told otherwise. macOS takes only digits and dots in both version
 * fields, so `x.y.z-beta.N` shows as `x.y.z` in Finder and counts as build `x.y.z.N`
 * (`bundleVersion` above); the app itself says the whole version.
 */
export function releaseInfoPlist(version: string): string {
  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleShortVersionString</key>
	<string>${plainVersion(version)}</string>
	<!-- An app started from Finder has no locale, and \`pbcopy\` then garbles non-ASCII text. -->
	<key>LSEnvironment</key>
	<dict>
		<key>LC_CTYPE</key>
		<string>UTF-8</string>
	</dict>
</dict>
</plist>
`
}

/**
 * What the native app is compiled with. A pre-release gets data of its own and no feed: it is
 * downloaded by hand, and a feed would later put the stable app, which reads other data, in its
 * place.
 */
export function buildEnvironment(version: string, feed: UpdaterFeed): Record<string, string> {
  const product = desktopProduct(version)
  const names = { PRODUCT_NAME: product.name, PRODUCT_PROGRAM: product.program }
  if (product.dataId) return { ...names, PAIRDRAW_DATA_ID: product.dataId }
  return {
    ...names,
    PAIRDRAW_UPDATE_ENDPOINT: feed.endpoint,
    PAIRDRAW_UPDATE_PUBLIC_KEY: feed.pubkey
  }
}
