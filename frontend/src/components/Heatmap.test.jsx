import React, { useState } from "react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Heatmap } from "./Heatmap.jsx";
import { palettes } from "../theme/tokens.js";

/* Today is Thursday 2026-12-24, so the grid runs from Sunday 2025-12-21 (369 days, 53 weeks). */
const css = readFileSync(resolve(process.cwd(), "src/theme/base.css"), "utf8");
let sheet;

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 11, 24, 12));
  sheet = document.head.appendChild(document.createElement("style"));
  sheet.textContent = css;
});
afterEach(() => {
  sheet.remove();
  vi.useRealTimers();
});

const day = (d) => new Date(2026, 11, d).toLocaleDateString([], { month: "short", day: "numeric", year: "numeric" });
const times = (n, d) => Array(n).fill(`2026-12-${d}`);
/* Counts 1, 2, 3, 4, 6 and 7; 2026-12-24 (today) has none. */
const completions = [...times(1, 18), ...times(2, 19), ...times(3, 20), ...times(4, 21), ...times(6, 22), ...times(7, 23)];

const show = (C = palettes.light, done = completions) =>
  render(<div className="app"><Heatmap C={C} completions={done} /></div>).container;

/* The declarations that the base.css rules give this element. A later rule wins. */
function styleOf(el) {
  const props = ["width", "height", "border-radius", "background"];
  const rules = [...sheet.sheet.cssRules].filter((rule) => rule.selectorText && el.matches(rule.selectorText));
  const declared = rules.flatMap((rule) => props.map((p) => [p, rule.style.getPropertyValue(p)]));
  return Object.fromEntries(declared.filter(([, value]) => value));
}

const heatVar = (el, n) => el.closest('[style*="--heat-0"]')?.style.getPropertyValue(`--heat-${n}`);

/* The colour a person sees: inline, or from base.css with its variable resolved. */
function colourOf(el) {
  const bg = el.style.background || styleOf(el).background || "";
  const probe = document.createElement("div");
  probe.style.background = bg.replace(/var\(--heat-(\d)\)/, (_, n) => heatVar(el, n));
  return probe.style.background;
}
const rgb = (hex) => `rgb(${[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).join(", ")})`;

describe("Heatmap look (R-201, D-61, A102)", () => {
  it.each([
    [24, 0, 0], [18, 1, 1], [19, 2, 2], [20, 3, 2], [21, 4, 3], [22, 6, 3], [23, 7, 4],
  ])("draws Dec %i with %i completions at level %i", (d, n, level) => {
    show();
    const cell = screen.getByTitle(`${n} on ${day(d)}`);
    expect([...cell.classList].filter((c) => /^heat-\d$/.test(c))).toEqual([`heat-${level}`]);
    expect(styleOf(cell)).toEqual({
      width: "12px", height: "12px", "border-radius": "3px", background: `var(--heat-${level})`,
    });
  });

  it.each(["light", "dark"])("gives the %s palette to the variables and the legend", (name) => {
    const C = palettes[name];
    const colours = [C.heatEmpty, ...C.heatRamp];
    show(C);
    const cell = screen.getByTitle(`0 on ${day(24)}`);
    expect([0, 1, 2, 3, 4].map((n) => heatVar(cell, n))).toEqual(colours);
    const legend = [...screen.getByText("Less").parentElement.children];
    const squares = legend.slice(legend.indexOf(screen.getByText("Less")) + 1, legend.indexOf(screen.getByText("More")));
    expect(squares.map(colourOf)).toEqual(colours.map(rgb));
  });

  it("gives no title and no level to the days after today", () => {
    const root = show();
    expect(root.querySelectorAll("[title]")).toHaveLength(369);
    const week = [...screen.getByTitle(`0 on ${day(24)}`).parentElement.children];
    expect(week).toHaveLength(7);
    expect(week.slice(5).map((c) => [c.getAttribute("title"), c.getAttribute("class")])).toEqual([[null, null], [null, null]]);
  });

  it("keeps the month labels, the weekday labels and the total", () => {
    show();
    const months = [...screen.getByText("Jan").parentElement.children].map((c) => c.textContent);
    expect(months).toHaveLength(53);
    expect(months.filter(Boolean).join(" ")).toBe("Dec Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec");
    expect(months.indexOf("Jan")).toBe(2);
    const days = [...screen.getByText("Mon").parentElement.children].map((c) => c.textContent);
    expect(days).toEqual(["", "Mon", "", "Wed", "", "Fri", ""]);
    expect(screen.getByText("23 contributions in the last year")).toBeInTheDocument();
  });

  it.each([
    [[], "0 contributions in the last year", 369],
    [times(1, 18), "1 contribution in the last year", 368],
  ])("shows the total for %j", (done, total, empty) => {
    const root = show(palettes.light, done);
    expect(screen.getByText(total)).toBeInTheDocument();
    expect(root.querySelectorAll("[title].heat-0")).toHaveLength(empty);
  });
});

describe("Heatmap rendering (R-202, D-61, ST-19)", () => {
  function Parent({ first, next }) {
    const [state, setState] = useState({ ...first, tick: 0 });
    return (
      <div className="app">
        <button onClick={() => setState((s) => ({ ...s, ...next, tick: s.tick + 1 }))}>parent {state.tick}</button>
        <Heatmap C={state.C} completions={state.completions} />
      </div>
    );
  }

  it("does not render again when the parent renders with the same C and completions", () => {
    const read = vi.fn(() => palettes.light.heatEmpty);
    const C = { ...palettes.light };
    Object.defineProperty(C, "heatEmpty", { enumerable: true, get: read });
    render(<Parent first={{ C, completions }} next={{}} />);
    expect(read).toHaveBeenCalled();
    read.mockClear();
    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByRole("button")).toHaveTextContent("parent 1");
    expect(read).not.toHaveBeenCalled();
  });

  it("renders again when the completions change", () => {
    render(<Parent first={{ C: palettes.light, completions }} next={{ completions: [...completions, "2026-12-24"] }} />);
    fireEvent.click(screen.getByRole("button"));
    expect(screen.getByTitle(`1 on ${day(24)}`)).toHaveClass("heat-1");
    expect(screen.getByText("24 contributions in the last year")).toBeInTheDocument();
  });

  it("renders again when C changes", () => {
    render(<Parent first={{ C: palettes.light, completions }} next={{ C: palettes.dark }} />);
    fireEvent.click(screen.getByRole("button"));
    expect(heatVar(screen.getByTitle(`0 on ${day(24)}`), 0)).toBe(palettes.dark.heatEmpty);
  });
});
