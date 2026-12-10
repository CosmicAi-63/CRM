# Simple CRM

A very simple contact list for your Mac. After each conversation, save who you talked to and what you talked about. Then export everything to Excel or CSV.

- **Private:** contacts stay on your computer, in one file. There is no account, no cloud, and no tracking.
- **Small:** a native Mac app built with [Tauri](https://tauri.app) (Rust). It uses the Mac's own Safari engine, so it does not ship a browser.
- **Updates itself:** when a new version is out, the app shows **Update now**. One click installs it.

> Platform: **Mac with Apple chip (M1 or newer)**, macOS 11 Big Sur or later.

---

## Features

- Fields: name (required), email, phone, company, status (Lead / Prospect / Client), follow-up date, date (filled in for you), and "What we talked about".
- Search by name, company, email, phone, status, or notes.
- Click a contact to edit it. **Right-click** a contact to **Edit** or **Delete** it.
- **Export Excel** (.xlsx) and **Export CSV** buttons.
- **Auto / Light / Dark** look. Auto follows your Mac.
- Late follow-ups show in red. Follow-ups due today show "Today".

## Install

1. Open the [latest release](https://github.com/CosmicAi-63/crm/releases/latest).
2. Download the file that ends in **`_aarch64.dmg`**.
3. Double-click the `.dmg`. Drag **Simple CRM** into **Applications**.
4. Open **Simple CRM** from Applications.

### "Apple could not verify Simple CRM"

You will see this message the first time. The app is not registered with Apple (that costs $99 a year), so macOS asks you to confirm one time.

1. Click **Done** (not "Move to Trash").
2. Open **System Settings > Privacy & Security**.
3. Scroll down. Next to "Simple CRM was blocked", click **Open Anyway**.
4. Enter your Mac password, then click **Open**.

You only do this once. Updates normally install without the message.

<details>
<summary>Other option: use Terminal</summary>

```sh
xattr -dr com.apple.quarantine "/Applications/Simple CRM.app"
```

Then open the app as normal.
</details>

If macOS asks for access to your **Documents** folder, click **Allow**. The app saves your contacts there.

## Your data

| What | Where |
|---|---|
| Contacts | `~/Documents/Simple CRM/contacts.json` |
| Backup of the last save | `~/Documents/Simple CRM/contacts.backup.json` |
| Look setting | `~/Documents/Simple CRM/settings.json` |

- To open the folder: **File > Show Data File**.
- To move to a new Mac: copy the `Simple CRM` folder into `Documents` on the new Mac.
- Every person who installs the app has their own separate list. Nothing is shared.
- If the contacts file ever gets damaged, the app opens the backup instead and never writes over the damaged file.

## Updates

- The app checks for a new version each time it opens.
- If there is one, a bar shows **Version X is ready to install**. Click **Update now**. The app restarts on the new version.
- To check by hand: **Simple CRM > Check for Updates…**
- Updates never touch your contacts.
- Each update is signed. The app installs only updates signed with this project's private key.

## Keyboard shortcuts

| Action | Keys |
|---|---|
| New contact | ⌘N |
| Search | ⌘F |
| Save the form | ⌘Enter |
| Close the form | Esc |
| Export to Excel | ⌘E |
| Export to CSV | ⇧⌘E |

---

## For the maintainer

### Publish an update

1. Make the change.
2. Set the new version (this updates three files):
   ```sh
   node scripts/set-version.mjs 1.0.1
   ```
3. Commit, tag, and push:
   ```sh
   git commit -am "Release v1.0.1"
   git tag v1.0.1
   git push --follow-tags
   ```
4. GitHub Actions builds the app on an Apple Silicon Mac, signs the update, and publishes the release (about 5–10 minutes). Installed apps then show **Update now**.

The workflow needs one repository secret, `TAURI_SIGNING_PRIVATE_KEY` (Settings > Secrets and variables > Actions). If this key is lost, installed apps cannot accept new updates: you must make a new key, update `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`, and everyone must install the new version by hand one time.

### Build on your own Mac

Requirements: Xcode Command Line Tools (`xcode-select --install`), [Rust](https://rustup.rs), and Node.js 20 or later.

```sh
npm install
npm run dev      # run the app in development mode
npm run build    # build the .app and .dmg for Apple Silicon
cargo test --manifest-path src-tauri/Cargo.toml   # run the tests
```

The build is in `src-tauri/target/aarch64-apple-darwin/release/bundle/`.

### Project layout

```
src/                     Screens: index.html, styles.css, app.js (no framework)
src-tauri/src/store.rs   Saving, loading, backups, CSV and Excel export (with tests)
src-tauri/src/lib.rs     App setup, menu bar, and the commands the screens call
src-tauri/tauri.conf.json  App name, version, window, updater settings
scripts/set-version.mjs  Sets the version number in all files
.github/workflows/       Tests on every push; release build on every version tag
```

## License

[MIT](LICENSE)
