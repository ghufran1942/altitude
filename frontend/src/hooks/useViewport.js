import { useEffect, useState } from "react";

/* Layout breakpoints. At 1100px the page changes to tabs. At 640px a tree
   row has no room left and folds its buttons into the ⋯ menu. */
export function useViewport() {
  const [vp, setVp] = useState({ isPhone: false, isNarrow: false });
  useEffect(() => {
    const wide = window.matchMedia("(max-width: 1100px)");
    const narrow = window.matchMedia("(max-width: 640px)");
    const on = () => setVp({ isPhone: wide.matches, isNarrow: narrow.matches });
    on();
    [wide, narrow].forEach((mq) =>
      mq.addEventListener ? mq.addEventListener("change", on) : mq.addListener(on));
    return () => {
      [wide, narrow].forEach((mq) =>
        mq.removeEventListener ? mq.removeEventListener("change", on) : mq.removeListener(on));
    };
  }, []);
  return vp;
}
