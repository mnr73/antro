// Usage: node scripts/release/latest-json.mjs <folder with the signed packages> <vX.Y.Z>
// Writes the manifest the in-app updater reads.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import process from "node:process";

const [folder, tag] = process.argv.slice(2);
if (!folder || !/^v\d+\.\d+\.\d+/.test(tag ?? "")) {
    console.error("usage: node scripts/release/latest-json.mjs <folder> <vX.Y.Z>");
    process.exit(1);
}
const version = tag.slice(1);
const platform = (file) => ({
    signature: readFileSync(join(folder, `${file}.sig`), "utf8").trim(),
    url: `https://github.com/mnr73/antro/releases/download/${tag}/${file}`,
});

const manifest = {
    version,
    pub_date: new Date().toISOString(),
    platforms: {
        "linux-x86_64-deb": platform(`Antro_${version}_amd64.deb`),
        "linux-x86_64-appimage": platform(`Antro_${version}_amd64.AppImage`),
    },
};
writeFileSync(join(folder, "latest.json"), JSON.stringify(manifest, null, 2) + "\n");
