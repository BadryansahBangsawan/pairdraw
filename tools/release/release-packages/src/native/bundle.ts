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
 * The app reads draw.io diagrams and never writes them. On Windows they are not among the
 * associations: both of the bundler's installers make an associated app the default of its ending.
 * `open-with.nsh` and `openWithFragment` put the app under "Open with" there instead.
 */
const DIAGRAM_ASSOCIATION = {
  ext: ['drawio', 'dio'],
  name: 'draw.io Diagram',
  description: 'draw.io diagram',
  role: 'Viewer',
  mimeType: 'application/vnd.jgraph.mxfile',
  rank: 'Alternate'
}

/** Files of the Windows installers, from beside `desktop/tauri.conf.json`. */
const NSIS_HOOKS = '../rust/desktop/packaging/windows/open-with.nsh'
const OPEN_WITH_GROUP = 'OpenWithDiagrams'

/**
 * The MSI's side of `open-with.nsh`. Written for each product: the two apps must not share a
 * component, or removing one would leave its entries behind.
 */
export function openWithFragment(version: string): string {
  const { name, program } = desktopProduct(version)
  const progId = `${name}.drawio`
  const offered = DIAGRAM_ASSOCIATION.ext
    .map(
      (extension) =>
        `        <RegistryValue Root="HKMU" Key="Software\\Classes\\.${extension}\\OpenWithProgids" Name="${progId}" Type="string" Value="" />`
    )
    .join('\n')

  return `<?xml version="1.0" encoding="utf-8"?>
<Wix xmlns="http://schemas.microsoft.com/wix/2006/wi">
  <Fragment>
    <ComponentGroup Id="${OPEN_WITH_GROUP}">
      <Component Id="OpenWithDiagramsEntries" Directory="INSTALLDIR" Guid="*">
        <RegistryValue Root="HKMU" Key="Software\\Classes\\${progId}" Type="string" Value="${DIAGRAM_ASSOCIATION.description}" KeyPath="yes" />
        <RegistryValue Root="HKMU" Key="Software\\Classes\\${progId}\\DefaultIcon" Type="string" Value="[INSTALLDIR]${program}.exe,0" />
        <RegistryValue Root="HKMU" Key="Software\\Classes\\${progId}\\shell\\open\\command" Type="string" Value="&quot;[INSTALLDIR]${program}.exe&quot; &quot;%1&quot;" />
${offered}
      </Component>
    </ComponentGroup>
  </Fragment>
</Wix>
`
}

/**
 * Merged over the web-based app's `desktop/tauri.conf.json`, whose product name, identifier, icons
 * and minimum macOS stay in force for a stable release. `null` takes a value away.
 */
export function bundleConfig(
  version: string,
  feed: UpdaterFeed,
  files: { infoPlist: string; openWith: string },
  target: DesktopTarget
) {
  const product = desktopProduct(version)
  const types = target.includes('windows')
    ? FILE_ASSOCIATIONS
    : [...FILE_ASSOCIATIONS, DIAGRAM_ASSOCIATION]
  // The NSIS installer files a document type under this name alone. A pre-release that shared one
  // with the installed app would open its documents and, when removed, delete the entry.
  const associations = product.dataId
    ? types.map((type) => ({ ...type, name: `${type.name} (${product.name})` }))
    : types
  const numeric = msiVersion(version)
  const linuxFiles = {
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
          files: linuxFiles
        },
        rpm: {
          desktopTemplate: `${LINUX_PACKAGING}/release.desktop`,
          depends: RPM_DEPENDS,
          recommends: ['vulkan-loader', 'mesa-vulkan-drivers', 'gnome-keyring', ...RECOMMENDS],
          files: linuxFiles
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
        infoPlist: files.infoPlist
      },
      windows: {
        // The C++ in the program needs it, and a computer may not have it.
        bundleVCRuntime: true,
        nsis: { installerHooks: NSIS_HOOKS },
        wix: {
          fragmentPaths: [files.openWith],
          componentGroupRefs: [OPEN_WITH_GROUP],
          ...(numeric && { version: numeric })
        }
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
