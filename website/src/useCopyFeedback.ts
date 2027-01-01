import { useEffect, useRef, useState } from 'react';

export function useCopyFeedback(durationMs = 2000) {
  const [copiedText, setCopiedText] = useState<string | null>(null);
  const requestId = useRef(0);
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => {
    return () => {
      requestId.current += 1;
      window.clearTimeout(timer.current);
    };
  }, []);

  const copy = async (text: string) => {
    const id = ++requestId.current;
    window.clearTimeout(timer.current);
    setCopiedText(null);
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      return;
    }

    // 较早的写入可能更晚完成，只显示最近一次点击的结果。
    if (id !== requestId.current) return;
    setCopiedText(text);
    timer.current = window.setTimeout(() => setCopiedText(null), durationMs);
  };

  return { copiedText, copy };
}
