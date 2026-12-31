// Usage: node scripts/release/bump.mjs <major|minor|patch|X.Y.Z>
// Sets one version in package.json, tauri.conf.json, Cargo.toml and Cargo.lock.
import { readFileSync, writeFileSync } from "node:fs";
import process from "node:process";

const current = JSON.parse(readFileSync("package.json", "utf8")).version;
const [major, minor, patch] = current.split(".").map(Number);
const arg = process.argv[2];
const next =
    {
        major: `${major + 1}.0.0`,
        minor: `${major}.${minor + 1}.0`,
        patch: `${major}.${minor}.${patch + 1}`,
    }[arg] ?? arg;
if (!/^\d+\.\d+\.\d+$/.test(next ?? "")) {
    console.error("usage: node scripts/release/bump.mjs <major|minor|patch|X.Y.Z>");
    process.exit(1);
}

const replace = (file, pattern) => {
    const text = readFileSync(file, "utf8");
    if (!pattern.test(text)) throw new Error(`version not found in ${file}`);
    writeFileSync(file, text.replace(pattern, `$1${next}`));
};
replace("package.json", /("version": ")[^"]+/);
replace("src-tauri/tauri.conf.json", /("version": ")[^"]+/);
replace("src-tauri/Cargo.toml", /^(version = ")[^"]+/m);
replace("src-tauri/Cargo.lock", /(name = "antro"\nversion = ")[^"]+/);

console.log(`${current} -> ${next}
next: git commit -am "chore: release v${next}" && git tag v${next} && git push origin main v${next}`);
