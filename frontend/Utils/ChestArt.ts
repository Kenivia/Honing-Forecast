// The chests' art the game-file scripts cut out (scanner_setup/templates/ChestIcons/<icon>.png), by icon name.
const DIR = "../../scanner_setup/templates/ChestIcons/";
const ART = import.meta.glob<string>(
  "../../scanner_setup/templates/ChestIcons/*.png",
  { eager: true, query: "?url", import: "default" },
);

export const chest_art = (icon: string): string | undefined =>
  ART[`${DIR}${icon}.png`];
