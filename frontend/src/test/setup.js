import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

/* Some test files run without a DOM (// @vitest-environment node). */
const hasDom = typeof window !== "undefined";

/* jsdom has no matchMedia. Tests pick the layout with setViewport(). */
let viewportWidth = 1280;
export function setViewport(width) {
  viewportWidth = width;
}
if (hasDom) {
  window.matchMedia = (query) => {
    const max = Number(/max-width:\s*(\d+)px/.exec(query)?.[1]);
    return {
      matches: Number.isFinite(max) ? viewportWidth <= max : false,
      media: query,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
    };
  };
}

afterEach(() => {
  if (!hasDom) return;
  cleanup();
  viewportWidth = 1280;
  localStorage.clear();
});
