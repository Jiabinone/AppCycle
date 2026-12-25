import { useState } from 'react';
import { Check, Copy, Terminal } from 'lucide-react';
import type { Dictionary } from '../i18n/types';
import { SITE } from '../data/site';

interface CliSectionProps {
  t: Dictionary;
}

export function CliSection({ t }: CliSectionProps) {
  const [category, setCategory] = useState<'all' | 'inspect' | 'runtime' | 'clean' | 'migrate'>('all');
  const [selectedCmd, setSelectedCmd] = useState(t.cliSection.commands[0].command);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  const visibleCommands =
    category === 'all'
      ? t.cliSection.commands
      : t.cliSection.commands.filter((c) => c.category === category);

  const activeCommand =
    visibleCommands.find((c) => c.command === selectedCmd) ??
    t.cliSection.commands.find((c) => c.command === selectedCmd) ??
    visibleCommands[0];

  const handleCopy = async (text: string, key: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedKey(key);
      window.setTimeout(() => setCopiedKey(null), 2000);
    } catch {
      // Ignore clipboard failures
    }
  };

  return (
    <section id="cli" className="border-t border-white/[0.06] bg-[#08090a] py-24 lg:py-32">
      <div className="site-container">
        <div className="flex flex-col justify-between gap-6 lg:flex-row lg:items-end">
          <div className="max-w-2xl">
            <h2 className="text-heading">{t.cliSection.heading}</h2>
            <p className="mt-4 text-[16px] leading-[1.6] text-[#8a8f98]">
              {t.cliSection.subheading}
            </p>
          </div>

          <button
            type="button"
            onClick={() => handleCopy(SITE.commands.cliSymlink, 'symlink')}
            className="inline-flex h-10 shrink-0 items-center gap-2 rounded-md border border-white/[0.1] bg-[#0e0f11] px-3.5 font-mono text-[12px] text-white/80 transition-colors hover:border-white/[0.2] hover:text-white"
          >
            <Terminal className="h-3.5 w-3.5 text-[#8a8f98]" />
            <span className="truncate max-w-[260px] sm:max-w-none">ln -sf .../AppCycle /opt/homebrew/bin/appcycle</span>
            {copiedKey === 'symlink' ? (
              <Check className="h-3.5 w-3.5 text-[#22c55e]" />
            ) : (
              <Copy className="h-3.5 w-3.5 text-[#8a8f98]" />
            )}
          </button>
        </div>

        <div className="mt-10 grid gap-6 lg:grid-cols-12">
          <div className="lg:col-span-6">
            <div className="flex flex-wrap gap-1.5">
              {t.cliSection.categories.map((cat) => {
                const active = cat.id === category;
                return (
                  <button
                    key={cat.id}
                    type="button"
                    onClick={() => {
                      setCategory(cat.id);
                      const first =
                        cat.id === 'all'
                          ? t.cliSection.commands[0]
                          : t.cliSection.commands.find((c) => c.category === cat.id);
                      if (first) setSelectedCmd(first.command);
                    }}
                    className={`min-h-[34px] rounded-md border px-3 text-[12.5px] font-medium transition-colors ${
                      active
                        ? 'border-white/[0.18] bg-white/[0.09] text-white'
                        : 'border-white/[0.07] bg-[#0e0f11] text-[#8a8f98] hover:border-white/[0.14] hover:text-white'
                    }`}
                  >
                    {cat.label}
                  </button>
                );
              })}
            </div>

            <div className="subtle-scroll mt-4 max-h-[372px] space-y-1.5 overflow-y-auto pr-1">
              {visibleCommands.map((item) => {
                const selected = activeCommand.command === item.command;
                return (
                  <button
                    key={item.command}
                    type="button"
                    onClick={() => setSelectedCmd(item.command)}
                    className={`w-full rounded-xl border px-4 py-3 text-left transition-colors ${
                      selected
                        ? 'border-white/[0.16] bg-[#141517]'
                        : 'border-white/[0.06] bg-[#0e0f11] hover:border-white/[0.12]'
                    }`}
                  >
                    <code className="block font-mono text-[12.5px] font-medium text-white">
                      {item.command}
                    </code>
                    <p className="mt-1 text-[12.5px] leading-[1.5] text-[#8a8f98]">
                      {item.description}
                    </p>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="flex flex-col justify-between overflow-hidden rounded-xl border border-white/[0.08] bg-[#0b0c0e] lg:col-span-6">
            <div>
              <div className="flex items-center justify-between border-b border-white/[0.06] bg-[#111215] px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <span className="h-2.5 w-2.5 rounded-full bg-white/15" />
                  <span className="h-2.5 w-2.5 rounded-full bg-white/15" />
                  <span className="h-2.5 w-2.5 rounded-full bg-white/15" />
                  <span className="ml-2 font-mono text-[12px] text-[#8a8f98]">appcycle — zsh</span>
                </div>
                <button
                  type="button"
                  onClick={() => handleCopy(activeCommand.command, 'cmd')}
                  className="inline-flex h-7 items-center gap-1.5 rounded-md border border-white/[0.1] bg-white/[0.03] px-2.5 font-mono text-[11.5px] text-white/80 hover:bg-white/[0.08]"
                >
                  {copiedKey === 'cmd' ? (
                    <>
                      <Check className="h-3 w-3 text-[#22c55e]" />
                      <span>{t.cliSection.copiedLabel}</span>
                    </>
                  ) : (
                    <>
                      <Copy className="h-3 w-3" />
                      <span>{t.cliSection.copyLabel}</span>
                    </>
                  )}
                </button>
              </div>

              <div className="p-5 font-mono text-[13px] leading-[1.8]">
                <div className="flex items-start gap-2 text-white">
                  <span className="select-none text-[#8a8f98]">$</span>
                  <span className="break-all">{activeCommand.command}</span>
                </div>
                <div className="mt-4 space-y-1 text-[#8a8f98]">
                  {activeCommand.sampleOutput.map((line) => (
                    <div key={line} className="overflow-x-auto whitespace-pre text-[12.5px]">
                      {line}
                    </div>
                  ))}
                </div>
              </div>
            </div>

            <div className="border-t border-white/[0.06] bg-[#0e0f11] px-5 py-3 text-[12.5px] text-[#8a8f98]">
              {activeCommand.description}
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
