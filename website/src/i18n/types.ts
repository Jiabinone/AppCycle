export type Locale = 'zh' | 'en';

export type HeroTabId =
  | 'apps'
  | 'runtime'
  | 'discover'
  | 'updates'
  | 'cleanup'
  | 'startup';

export interface HeroTabItem {
  id: HeroTabId;
  label: string;
  image: string;
  alt: string;
  caption: string;
}

export interface ShowcaseStep {
  id: string;
  title: string;
  description: string;
  image: string;
  alt: string;
  meta: string;
}

export interface ModuleMiniTab {
  id: string;
  label: string;
  title: string;
  description: string;
  image: string;
  alt: string;
  bullets: string[];
}

export interface CliCommandItem {
  command: string;
  category: 'all' | 'inspect' | 'runtime' | 'clean' | 'migrate';
  description: string;
  sampleOutput: string[];
}

export interface ComparisonRow {
  capability: string;
  appcycle: string;
  alternatives: string;
}

export interface FaqItem {
  question: string;
  answer: string[];
  codeBlock?: string;
}

export interface Dictionary {
  meta: {
    title: string;
    description: string;
  };
  skipToContent: string;
  nav: {
    features: string;
    runtime: string;
    cli: string;
    install: string;
    faq: string;
    download: string;
    toggleLangLabel: string;
  };
  hero: {
    eyebrowPrefix: string;
    eyebrowBadge: string;
    eyebrowSuffix: string;
    headline: string;
    subheadlineLead: string;
    subheadlineLink: string;
    subheadlineTail: string;
    primaryCta: string;
    secondaryCta: string;
    brewHint: string;
    copied: string;
    zoomHint: string;
    popoverAlt: string;
    tabs: HeroTabItem[];
  };
  techStrip: {
    label: string;
    items: string[];
  };
  runtimeTheater: {
    heading: string;
    subheading: string;
    ctaLabel: string;
    steps: ShowcaseStep[];
  };
  loopSection: {
    heading: string;
    subheading: string;
    tabs: ModuleMiniTab[];
  };
  ecosystemSection: {
    heading: string;
    subheading: string;
    pills: { name: string; tag: string }[];
    wildcard: string;
  };
  bentoSection: {
    heading: string;
    subheading: string;
    cards: {
      id: string;
      title: string;
      description: string;
      metric?: string;
    }[];
  };
  cliSection: {
    heading: string;
    subheading: string;
    symlinkLabel: string;
    copyLabel: string;
    copiedLabel: string;
    categories: { id: 'all' | 'inspect' | 'runtime' | 'clean' | 'migrate'; label: string }[];
    commands: CliCommandItem[];
  };
  comparisonSection: {
    heading: string;
    subheading: string;
    colCapability: string;
    colAppCycle: string;
    colOthers: string;
    rows: ComparisonRow[];
  };
  installAndFaq: {
    installHeading: string;
    installSubheading: string;
    tabs: {
      homebrew: { label: string; desc: string; note: string };
      release: { label: string; desc: string; cta: string; checks: string[] };
      source: { label: string; desc: string; note: string };
    };
    faqHeading: string;
    faqs: FaqItem[];
  };
  closingCta: {
    heading: string;
    subheading: string;
    primaryCta: string;
    secondaryCta: string;
  };
  footer: {
    tagline: string;
    productTitle: string;
    resourcesTitle: string;
    communityTitle: string;
    productLinks: { label: string; href: string }[];
    resourceLinks: { label: string; href: string; external?: boolean }[];
    communityLinks: { label: string; href: string }[];
    copyright: string;
  };
  lightbox: {
    closeLabel: string;
    escHint: string;
  };
}
