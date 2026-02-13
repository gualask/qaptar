import { useCallback, useEffect, useRef, useState } from "react";

type UseLivePreviewAutoFollowArgs = {
  itemCount: number;
  topThresholdPx?: number;
};

export function useLivePreviewAutoFollow(args: UseLivePreviewAutoFollowArgs) {
  const [autoFollow, setAutoFollow] = useState(true);
  const scrollerRef = useRef<HTMLDivElement | null>(null);
  const topThresholdPx = args.topThresholdPx ?? 8;

  useEffect(() => {
    if (args.itemCount === 0) {
      setAutoFollow(true);
    }
  }, [args.itemCount]);

  const onScroll = useCallback(() => {
    const scroller = scrollerRef.current;
    if (!scroller) return;
    const nearTop = scroller.scrollTop <= topThresholdPx;
    setAutoFollow((prev) => (prev === nearTop ? prev : nearTop));
  }, [topThresholdPx]);

  const jumpToLatest = useCallback(() => {
    const scroller = scrollerRef.current;
    if (scroller) {
      scroller.scrollTop = 0;
    }
    setAutoFollow(true);
  }, []);

  return {
    autoFollow,
    scrollerRef,
    onScroll,
    jumpToLatest,
  };
}
