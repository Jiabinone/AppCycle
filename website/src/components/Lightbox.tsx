import { useEffect } from 'react';
import { X } from 'lucide-react';
import type { Dictionary } from '../i18n/types';

interface LightboxProps {
  src: string | null;
  alt: string;
  t: Dictionary;
  onClose: () => void;
}

export function Lightbox({ src, alt, t, onClose }: LightboxProps) {
  useEffect(() => {
    if (!src) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [src, onClose]);

  if (!src) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={alt}
      onClick={onClose}
      className="fixed inset-0 z-50 flex flex-col items-center justify-center bg-black/88 p-4 backdrop-blur-md sm:p-8"
    >
      <div
        className="relative flex max-h-[90vh] max-w-6xl flex-col items-end"
        onClick={(e) => e.stopPropagation()}
      >
        <button
          type="button"
          onClick={onClose}
          aria-label={t.lightbox.closeLabel}
          className="mb-3 inline-flex h-10 items-center gap-1.5 rounded-lg border border-white/15 bg-[#161922] px-3.5 text-[13px] font-medium text-white hover:bg-[#1f2430]"
        >
          <X className="h-4 w-4" />
          <span>{t.lightbox.escHint}</span>
        </button>

        <img
          src={src}
          alt={alt}
          className="max-h-[82vh] w-auto rounded-xl border border-white/15 bg-[#111216] object-contain shadow-2xl"
        />
      </div>
    </div>
  );
}
