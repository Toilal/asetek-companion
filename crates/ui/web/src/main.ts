import { createPinia } from "pinia";
import { createApp } from "vue";
import App from "./App.vue";
import vuetify from "./vuetify.ts";

createApp(App).use(createPinia()).use(vuetify).mount("#app");
