/* The one place for colours and fonts.

   Components get the palette as the `C` prop, because SVG charts and the
   heatmap need real colour values. The same values are also CSS variables
   (--c-<name>) on the app's root element, for the classes in base.css. */

export const palettes = {
  light: {
    bg: "#F3F6F8", surface: "#FFFFFF", surface2: "#EDF1F4", ink: "#17242F", muted: "#5C6B78",
    border: "#DDE4E9", accent: "#0F7C66", accentInk: "#FFFFFF", amber: "#C98A12",
    danger: "#B9483A", ringTrack: "#E3E9ED",
    heatEmpty: "#EBEDF0", heatRamp: ["#9BE9A8", "#40C463", "#30A14E", "#216E39"],
  },
  dark: {
    bg: "#101820", surface: "#18222C", surface2: "#1F2B37", ink: "#E9EEF2", muted: "#8CA0AE",
    border: "#2A3743", accent: "#35B597", accentInk: "#0B1B17", amber: "#E5B14C",
    danger: "#E07A6B", ringTrack: "#26323E",
    heatEmpty: "#1B2530", heatRamp: ["#0E4429", "#006D32", "#26A641", "#39D353"],
  },
};

export const fonts = {
  body: "'Inter', system-ui, -apple-system, sans-serif",
  display: "'Archivo', 'Inter', system-ui, sans-serif",
};

export const themeFor = (dark) => (dark ? palettes.dark : palettes.light);

const kebab = (s) => s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

/* The palette as CSS custom properties, for a style={} object. */
export function themeVars(C) {
  const vars = { "--font-body": fonts.body, "--font-display": fonts.display };
  for (const [k, v] of Object.entries(C)) if (typeof v === "string") vars[`--c-${kebab(k)}`] = v;
  return vars;
}
