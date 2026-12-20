import { useCallback, useState } from "react";
import { uid } from "../lib/util.js";

/* Short messages in the corner. Each one closes itself after 10 s. */
export function useToasts() {
  const [toasts, setToasts] = useState([]);
  const dismissToast = useCallback((id) => setToasts((x) => x.filter((y) => y.id !== id)), []);
  const pushToast = useCallback((t) => {
    const id = uid();
    setToasts((x) => [...x, { id, ...t }]);
    setTimeout(() => dismissToast(id), 10000);
  }, [dismissToast]);
  return { toasts, pushToast, dismissToast };
}
