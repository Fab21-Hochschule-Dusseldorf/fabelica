// The Fabelica library's ISA-101 palette (#24): its symbols use the light values only, and each value
// is drawn as its role's CSS variable, so that the dark theme gets the role's dark value.
import palette from "../src-tauri/modelica/Fabelica/Resources/Palette/isa101.json";

/** The role of a symbol's color (`#rrggbb`), if the palette has it. */
export const roleOfColor = new Map(Object.entries(palette.symbols).map(([hex, role]) => [hex.toLowerCase(), role]));
/** A role's CSS variable. */
export const roleVar = (role: string) => `--isa-${role.replaceAll("_", "-")}`;

// (the roles' values as CSS variables: light, and dark under html.dark; not where there is no page)
if (typeof document !== "undefined") {
  const vars = (values: Record<string, string>) => Object.entries(values).map(([k, v]) => `${roleVar(k)}: ${v};`).join(" ");
  const style = document.createElement("style");
  style.textContent = `:root { ${vars(palette.roles)} } html.dark { ${vars(palette.dark)} }`;
  document.head.append(style);
}
