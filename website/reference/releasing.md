# Releasing

## Once

1. Repository **Settings → Pages → Source: GitHub Actions**.
2. Add the update signing key as the Actions secret `TAURI_SIGNING_PRIVATE_KEY` (the whole private
   key file). A key without a password needs no other secret; otherwise also set
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

```sh
gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/antro.key
```

Back the key up. Without it, installed apps cannot be updated again. Its public half is in
`src-tauri/tauri.conf.json`.

## Every release

```sh
node scripts/release/bump.mjs patch   # or minor, major, 1.2.3
```

Add the version to `CHANGELOG.md`, then run the two git commands the script prints. The tag
starts the workflow, which runs the checks, builds the `.deb`, AppImage and `antrod` on Ubuntu
22.04, signs them and publishes the release with `latest.json` and `checksums.txt`.

For the first release the version is already 0.1.0: just tag `v0.1.0`.
