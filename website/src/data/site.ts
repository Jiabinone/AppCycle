export const SITE = {
  name: 'AppCycle',
  version: __APP_VERSION__,
  bundleSize: '7.0 MB',
  bundleGate: '7.5 MB',
  unitTests: 191,
  repoSlug: 'Jiabinone/AppCycle',
  repoUrl: 'https://github.com/Jiabinone/AppCycle',
  releasesUrl: 'https://github.com/Jiabinone/AppCycle/releases/latest',
  allReleasesUrl: 'https://github.com/Jiabinone/AppCycle/releases',
  websiteUrl: 'https://jiabinone.github.io/AppCycle/',
  tapRepo: 'jiabinone/tap',
  linuxDoUrl: 'https://linux.do',
  gpuiUrl: 'https://github.com/zed-industries/gpui',
  starHistoryUrl: 'https://www.star-history.com/#Jiabinone/AppCycle&Date',
  cert: {
    name: 'AppCycle Local Dev',
    validUntil: '2036-12-20',
    sha1: 'f6215593f0fb040b3f6ec35e77a5a13f5a8e0754',
    designatedRequirement:
      'identifier "com.appcycle.desktop" and certificate leaf = H"f6215593f0fb040b3f6ec35e77a5a13f5a8e0754"',
  },
  commands: {
    homebrew: [
      'brew tap jiabinone/tap',
      'brew trust jiabinone/tap',
      'brew install --cask jiabinone/tap/appcycle',
    ].join('\n'),
    homebrewOneLine: 'brew tap jiabinone/tap && brew trust jiabinone/tap && brew install --cask jiabinone/tap/appcycle',
    cliSymlink: 'ln -sf /Applications/AppCycle.app/Contents/MacOS/AppCycle /opt/homebrew/bin/appcycle',
    sourceBuild: [
      'git config core.hooksPath .githooks',
      './scripts/verify_guards.sh && ./scripts/check_dependencies.sh && ./scripts/check.sh',
      './scripts/install.sh',
    ].join('\n'),
  },
} as const;

export function assetUrl(relativePath: string): string {
  const base = import.meta.env.BASE_URL.endsWith('/')
    ? import.meta.env.BASE_URL
    : `${import.meta.env.BASE_URL}/`;
  return `${base}${relativePath.replace(/^\//, '')}`;
}
