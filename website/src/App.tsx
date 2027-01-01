import { useEffect, useState } from 'react';
import type { Locale } from './i18n/types';
import { zh } from './i18n/zh';
import { en } from './i18n/en';
import { Navbar } from './components/Navbar';
import { Hero } from './components/Hero';
import { RuntimeTheater } from './components/RuntimeTheater';
import { LoopShowcase } from './components/LoopShowcase';
import { EcosystemWall } from './components/EcosystemWall';
import { SecurityBento } from './components/SecurityBento';
import { CliSection } from './components/CliSection';
import { ComparisonTable } from './components/ComparisonTable';
import { InstallAndFaq } from './components/InstallAndFaq';
import { ClosingCta } from './components/ClosingCta';
import { Footer } from './components/Footer';
import { Lightbox } from './components/Lightbox';

const LOCALE_KEY = 'appcycle-locale';

function getInitialLocale(): Locale {
  if (typeof window === 'undefined') return 'zh';
  const params = new URLSearchParams(window.location.search);
  const queryLang = params.get('lang');
  if (queryLang === 'en' || queryLang === 'zh') return queryLang;
  try {
    return window.localStorage.getItem(LOCALE_KEY) === 'en' ? 'en' : 'zh';
  } catch {
    return 'zh';
  }
}

export function App() {
  const [locale, setLocale] = useState<Locale>(getInitialLocale);
  const [zoomed, setZoomed] = useState<{ src: string; alt: string } | null>(null);

  const t = locale === 'zh' ? zh : en;

  useEffect(() => {
    document.documentElement.lang = locale === 'zh' ? 'zh-CN' : 'en';
    document.title = t.meta.title;
    const descMeta = document.querySelector('meta[name="description"]');
    if (descMeta) {
      descMeta.setAttribute('content', t.meta.description);
    }
    try {
      window.localStorage.setItem(LOCALE_KEY, locale);
    } catch {
      // 存储受限时仍允许在当前页面切换语言。
    }
  }, [locale, t.meta.description, t.meta.title]);

  const toggleLocale = () => {
    setLocale((prev) => (prev === 'zh' ? 'en' : 'zh'));
  };

  return (
    <div className="min-h-screen bg-[#08090a] text-[#f7f8f8]">
      <a
        href="#main-content"
        className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:rounded-md focus:bg-[#f7f8f8] focus:px-4 focus:py-2 focus:text-sm focus:font-medium focus:text-[#08090a]"
      >
        {t.skipToContent}
      </a>

      <Navbar t={t} locale={locale} onToggleLocale={toggleLocale} />

      <main id="main-content">
        <Hero t={t} onZoomImage={(src, alt) => setZoomed({ src, alt })} />
        <RuntimeTheater t={t} onZoomImage={(src, alt) => setZoomed({ src, alt })} />
        <LoopShowcase t={t} onZoomImage={(src, alt) => setZoomed({ src, alt })} />
        <EcosystemWall t={t} />
        <SecurityBento t={t} />
        <CliSection t={t} />
        <ComparisonTable t={t} />
        <InstallAndFaq t={t} />
        <ClosingCta t={t} />
      </main>

      <Footer t={t} />

      <Lightbox
        src={zoomed?.src ?? null}
        alt={zoomed?.alt ?? ''}
        t={t}
        onClose={() => setZoomed(null)}
      />
    </div>
  );
}
