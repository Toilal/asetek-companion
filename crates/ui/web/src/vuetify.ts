import "vuetify/styles";
import { createVuetify } from "vuetify";
import { aliases, mdi } from "vuetify/iconsets/mdi-svg";
import { en, es, fr } from "vuetify/locale";

export default createVuetify({
  icons: { defaultSet: "mdi", aliases, sets: { mdi } },
  locale: { locale: "en", fallback: "en", messages: { en, es, fr } },
  theme: {
    defaultTheme: "system",
    themes: {
      dark: {
        dark: true,
        colors: {
          background: "#0b0b0c",
          surface: "#141416",
          "surface-variant": "#2a2a2e",
          "on-surface-variant": "#ececee",
          primary: "#ff7a1a",
          "on-primary": "#160900",
          success: "#4cc38a",
          warning: "#f5b83d",
          error: "#ff6b61",
        },
      },
      light: {
        dark: false,
        colors: {
          background: "#f4f4f6",
          surface: "#ffffff",
          "surface-variant": "#2a2a2e",
          "on-surface-variant": "#ececee",
          primary: "#c04a00",
          "on-primary": "#ffffff",
          success: "#1b7a4b",
          warning: "#8a5a00",
          error: "#c2362b",
        },
      },
    },
  },
  defaults: {
    VAlert: { color: "surface" },
    VBtn: { variant: "flat", color: "primary", class: "text-none" },
    VCheckbox: { color: "primary", density: "compact", hideDetails: true },
    VSelect: { variant: "outlined", density: "compact", hideDetails: true, color: "primary" },
    VSlider: { color: "primary", hideDetails: true },
  },
});
