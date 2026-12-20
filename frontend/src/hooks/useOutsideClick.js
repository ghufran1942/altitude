import { useEffect } from "react";

/* While `open`, any click on the page calls `close`. A menu stops the
   click on itself with e.stopPropagation(). */
export function useOutsideClick(open, close) {
  useEffect(() => {
    if (!open) return;
    window.addEventListener("click", close);
    return () => window.removeEventListener("click", close);
  }, [open, close]);
}
