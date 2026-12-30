import { readFileSync } from "node:fs";
import { URL, fileURLToPath } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import vue from "@vitejs/plugin-vue";
import Icons from "unplugin-icons/vite";
import { defineConfig } from "vite";

/** ~icons/* modules have no side effects; without this unused icons end up in the bundle. */
function iconsTreeShaking() {
    return {
        name: "icons-tree-shaking",
        enforce: "post" as const,
        transform(code: string, id: string) {
            if (id.includes("~icons/")) {
                return { code, map: null, moduleSideEffects: false };
            }
        },
    };
}

// https://v2.tauri.app/start/frontend/vite/
const { version } = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8"));

export default defineConfig({
    define: { __APP_VERSION__: JSON.stringify(version) },
    plugins: [
        vue(),
        tailwindcss(),
        Icons({
            compiler: "vue3",
            // Icons here are decorative; the control around them carries the name.
            iconCustomizer: (_collection, _icon, props) => {
                props["aria-hidden"] = "true";
            },
        }),
        iconsTreeShaking(),
    ],
    resolve: {
        alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) },
    },
    clearScreen: false,
    server: { port: 1420, strictPort: true, host: "127.0.0.1" },
    build: { outDir: "dist", emptyOutDir: true, target: "es2022" },
});
