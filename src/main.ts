import { createPinia } from "pinia";
import { createApp } from "vue";

import App from "./App.vue";
import { useMachinesStore } from "./stores/machines";
import "./style.css";

const app = createApp(App).use(createPinia());

// The machine is chosen before anything is asked of it.
void useMachinesStore()
    .restore()
    .finally(() => app.mount("#app"));
