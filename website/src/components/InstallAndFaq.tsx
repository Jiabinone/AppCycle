import { useState } from 'react';
import { Check, ChevronDown, Copy, Download } from 'lucide-react';
import type { Dictionary } from '../i18n/types';
import { SITE } from '../data/site';
import { useCopyFeedback } from '../useCopyFeedback';

interface InstallAndFaqProps {
  t: Dictionary;
}

type InstallTab = 'homebrew' | 'release' | 'source';

export function InstallAndFaq({ t }: InstallAndFaqProps) {
  const [tab, setTab] = useState<InstallTab>('homebrew');
  const { copiedText, copy } = useCopyFeedback();
  const [openFaq, setOpenFaq] = useState<number | null>(0);

  const brewCopied = copiedText === SITE.commands.homebrew;
  const sourceCopied = copiedText === SITE.commands.sourceBuild;

  return (
    <>
      {/* Install Section */}
      <section id="install" className="border-t border-white/[0.06] bg-[#08090a] py-24 lg:py-32">
        <div className="site-container">
          <div className="mx-auto max-w-2xl text-center">
            <h2 className="text-heading">{t.installAndFaq.installHeading}</h2>
            <p className="mt-4 text-[16px] leading-[1.6] text-[#8a8f98]">
              {t.installAndFaq.installSubheading}
            </p>
          </div>

          <div className="mx-auto mt-10 max-w-3xl rounded-xl border border-white/[0.07] bg-[#0e0f11] p-5 sm:p-7">
            <div className="flex flex-wrap gap-2" role="tablist">
              {(['homebrew', 'release', 'source'] as const).map((id) => {
                const active = tab === id;
                return (
                  <button
                    key={id}
                    type="button"
                    role="tab"
                    aria-selected={active}
                    onClick={() => setTab(id)}
                    className={`min-h-[38px] rounded-md border px-3.5 text-[13.5px] font-medium transition-colors ${
                      active
                        ? 'border-white/[0.2] bg-white/[0.09] text-white'
                        : 'border-white/[0.07] bg-transparent text-[#8a8f98] hover:text-white'
                    }`}
                  >
                    {t.installAndFaq.tabs[id].label}
                  </button>
                );
              })}
            </div>

            <div className="mt-6">
              {tab === 'homebrew' && (
                <div>
                  <p className="text-[14.5px] text-white/80">{t.installAndFaq.tabs.homebrew.desc}</p>
                  <div className="mt-4 overflow-hidden rounded-lg border border-white/[0.08] bg-[#08090a]">
                    <div className="flex items-center justify-between border-b border-white/[0.06] px-4 py-2">
                      <span className="font-mono text-[12px] text-[#8a8f98]">Homebrew Tap</span>
                      <button
                        type="button"
                        onClick={() => copy(SITE.commands.homebrew)}
                        className="inline-flex h-7 items-center gap-1.5 rounded-md border border-white/[0.1] px-2.5 text-[12px] text-white/80 hover:bg-white/[0.06]"
                      >
                        {brewCopied ? (
                          <Check className="h-3.5 w-3.5 text-[#22c55e]" />
                        ) : (
                          <Copy className="h-3.5 w-3.5" />
                        )}
                        <span>{brewCopied ? t.cliSection.copiedLabel : t.cliSection.copyLabel}</span>
                      </button>
                    </div>
                    <pre
                      tabIndex={0}
                      className="overflow-x-auto p-4 font-mono text-[13px] leading-[1.85] text-white/90 focus-visible:-outline-offset-2"
                    >
                      {SITE.commands.homebrew}
                    </pre>
                  </div>
                  <p className="mt-3 font-mono text-[12px] text-[#8a8f98]">
                    {t.installAndFaq.tabs.homebrew.note}
                  </p>
                </div>
              )}

              {tab === 'release' && (
                <div>
                  <p className="text-[14.5px] text-white/80">{t.installAndFaq.tabs.release.desc}</p>
                  <ul className="mt-4 space-y-2 text-[13.5px] text-[#8a8f98]">
                    {t.installAndFaq.tabs.release.checks.map((item) => (
                      <li key={item} className="flex items-start gap-2">
                        <Check className="mt-0.5 h-4 w-4 shrink-0 text-white/80" />
                        <span>{item}</span>
                      </li>
                    ))}
                  </ul>
                  <div className="mt-6">
                    <a
                      href={SITE.releasesUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex h-10 items-center gap-2 rounded-md bg-[#f7f8f8] px-4 text-[14px] font-medium text-[#08090a] transition-colors hover:bg-white/90"
                    >
                      <Download className="h-4 w-4" />
                      <span>{t.installAndFaq.tabs.release.cta}</span>
                    </a>
                  </div>
                </div>
              )}

              {tab === 'source' && (
                <div>
                  <p className="text-[14.5px] text-white/80">{t.installAndFaq.tabs.source.desc}</p>
                  <div className="mt-4 overflow-hidden rounded-lg border border-white/[0.08] bg-[#08090a]">
                    <div className="flex items-center justify-between border-b border-white/[0.06] px-4 py-2">
                      <span className="font-mono text-[12px] text-[#8a8f98]">Source Build</span>
                      <button
                        type="button"
                        onClick={() => copy(SITE.commands.sourceBuild)}
                        className="inline-flex h-7 items-center gap-1.5 rounded-md border border-white/[0.1] px-2.5 text-[12px] text-white/80 hover:bg-white/[0.06]"
                      >
                        {sourceCopied ? (
                          <Check className="h-3.5 w-3.5 text-[#22c55e]" />
                        ) : (
                          <Copy className="h-3.5 w-3.5" />
                        )}
                        <span>{sourceCopied ? t.cliSection.copiedLabel : t.cliSection.copyLabel}</span>
                      </button>
                    </div>
                    <pre
                      tabIndex={0}
                      className="overflow-x-auto p-4 font-mono text-[13px] leading-[1.85] text-white/90 focus-visible:-outline-offset-2"
                    >
                      {SITE.commands.sourceBuild}
                    </pre>
                  </div>
                  <p className="mt-3 text-[12.5px] text-[#8a8f98]">
                    {t.installAndFaq.tabs.source.note}
                  </p>
                </div>
              )}
            </div>
          </div>
        </div>
      </section>

      {/* Orca-style frameless minimalist FAQ accordion */}
      <section id="faq" className="border-t border-white/[0.06] bg-[#08090a] py-24 lg:py-32">
        <div className="site-container">
          <div className="mx-auto max-w-3xl">
            <h2 className="text-heading text-center">{t.installAndFaq.faqHeading}</h2>

            <div className="mt-12 divide-y divide-white/[0.07] border-y border-white/[0.07]">
              {t.installAndFaq.faqs.map((faq, idx) => {
                const isOpen = openFaq === idx;
                return (
                  <div key={faq.question}>
                    <button
                      type="button"
                      onClick={() => setOpenFaq(isOpen ? null : idx)}
                      aria-expanded={isOpen}
                      className="flex min-h-[60px] w-full items-center justify-between gap-4 py-4 text-left text-[15.5px] font-medium tracking-[-0.01em] text-white transition-colors hover:text-white/80"
                    >
                      <span>{faq.question}</span>
                      <ChevronDown
                        className={`h-4 w-4 shrink-0 text-[#8a8f98] transition-transform duration-200 ${
                          isOpen ? 'rotate-180 text-white' : ''
                        }`}
                      />
                    </button>

                    {isOpen && (
                      <div className="pb-6 pr-4 text-[14.5px] leading-[1.7] text-[#8a8f98]">
                        <div className="space-y-2.5">
                          {faq.answer.map((para) => (
                            <p key={para}>{para}</p>
                          ))}
                        </div>
                        {faq.codeBlock && (
                          <pre
                            tabIndex={0}
                            className="mt-4 overflow-x-auto rounded-lg border border-white/[0.07] bg-[#0e0f11] p-4 font-mono text-[12px] leading-[1.75] text-white/80"
                          >
                            {faq.codeBlock}
                          </pre>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </div>
        </div>
      </section>
    </>
  );
}
