import { getCurrentWindow } from "@tauri-apps/api/window";
import { watch } from "vue";
import { useTheme } from "vuetify";
import type { Theme } from "./types.ts";

// The choice is known once the service answers: until then, that of the last time.
const KEY = "theme";

/** Applies a theme to the page and to the frame of the window. Without one, the system's. */
export function useWindowTheme(chosen: () => Theme | null | undefined) {
  const { change } = useTheme();
  const apply = (theme: Theme | null) => {
    change(theme ?? "system");
    void getCurrentWindow().setTheme(theme);
  };

  const last = localStorage.getItem(KEY);
  if (last === "light" || last === "dark") apply(last);

  watch(chosen, (theme) => {
    if (theme === undefined) return;
    if (theme) localStorage.setItem(KEY, theme);
    else localStorage.removeItem(KEY);
    apply(theme);
  });
}
