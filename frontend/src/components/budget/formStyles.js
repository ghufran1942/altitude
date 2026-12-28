/* Field and button styles shared by the budget forms. */

export const fieldStyle = (C, font) => ({
  padding: "8px 10px", borderRadius: 8, border: `1px solid ${C.border}`,
  background: C.bg, color: C.ink, fontFamily: font, fontSize: 13, width: "100%",
});
export const smallBtn = (C, font) => ({
  fontFamily: font, fontSize: 12, fontWeight: 600, cursor: "pointer",
  padding: "5px 10px", borderRadius: 7, border: `1px solid ${C.border}`,
  background: C.surface, color: C.muted,
});
