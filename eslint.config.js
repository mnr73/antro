import js from "@eslint/js";
import prettier from "eslint-plugin-prettier/recommended";
import vue from "eslint-plugin-vue";
import globals from "globals";
import tseslint from "typescript-eslint";

export default tseslint.config(
    {
        ignores: [
            "dist/**",
            "dist-release/**",
            "website/.vitepress/cache/**",
            "website/.vitepress/dist/**",
            "src-tauri/target/**",
            "node_modules/**",
            "src/env.d.ts",
            "scripts/probe/**",
        ],
    },
    js.configs.recommended,
    ...tseslint.configs.recommended,
    ...vue.configs["flat/recommended"],
    {
        files: ["**/*.{ts,vue}"],
        languageOptions: {
            ecmaVersion: 2022,
            globals: { ...globals.browser, __APP_VERSION__: "readonly" },
            parserOptions: { parser: tseslint.parser, extraFileExtensions: [".vue"] },
        },
        rules: {
            "vue/multi-word-component-names": "off",
            "vue/require-default-prop": "off",
            "@typescript-eslint/no-explicit-any": "warn",
            "@typescript-eslint/no-unused-vars": ["error", { argsIgnorePattern: "^_" }],
        },
    },
    {
        files: ["**/*.vue"],
        rules: { "vue/no-v-html": "off" },
    },
    {
        files: ["scripts/**/*.mjs", "*.config.{js,ts}"],
        languageOptions: { globals: globals.node },
    },
    prettier,
);
