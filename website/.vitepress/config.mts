import { defineConfig } from "vitepress";

// Served at https://mnr73.github.io/antro/
export default defineConfig({
    title: "Antro",
    description: "A desktop workspace for AI coding agents: chat first, not terminal first.",
    base: "/antro/",
    cleanUrls: true,
    head: [["link", { rel: "icon", href: "/antro/logo.svg" }]],
    themeConfig: {
        logo: "/logo.svg",
        nav: [
            { text: "Guide", link: "/guide/install" },
            { text: "Server", link: "/server/" },
            { text: "Releases", link: "https://github.com/mnr73/antro/releases" },
        ],
        sidebar: [
            {
                text: "Getting started",
                items: [
                    { text: "Install and update", link: "/guide/install" },
                    { text: "First run", link: "/guide/first-run" },
                ],
            },
            {
                text: "Using it",
                items: [
                    { text: "Sessions and chat", link: "/guide/sessions" },
                    { text: "Changes, files and details", link: "/guide/workspace" },
                    { text: "Providers and accounts", link: "/guide/providers" },
                    { text: "Settings and shortcuts", link: "/guide/settings" },
                    { text: "Skills for AI agents", link: "/guide/ai-skills" },
                ],
            },
            {
                text: "Running it on a server",
                items: [{ text: "Setup", link: "/server/" }],
            },
            {
                text: "Reference",
                items: [
                    { text: "Troubleshooting", link: "/reference/troubleshooting" },
                    { text: "Releasing", link: "/reference/releasing" },
                ],
            },
        ],
        socialLinks: [{ icon: "github", link: "https://github.com/mnr73/antro" }],
        editLink: { pattern: "https://github.com/mnr73/antro/edit/main/website/:path" },
        search: { provider: "local" },
        footer: {
            message: "Released under the MIT License.",
            copyright: "Copyright © 2026 mnrTech",
        },
    },
});
