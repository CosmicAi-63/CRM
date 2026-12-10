# Simple CRM

## ⬇️ [Download Simple CRM for Mac](https://github.com/CosmicAi-63/crm/releases/latest/download/Simple-CRM.dmg)

For Macs with an Apple chip (M1 or newer).

### Install

1. Click the download link above.
2. Open **Simple-CRM.dmg** from your Downloads folder.
3. Drag **Simple CRM** into **Applications**.
4. Open **Simple CRM** from Applications.

**If your Mac says "Apple could not verify Simple CRM"** (this happens one time only):

1. Click **Done**.
2. Open **System Settings > Privacy & Security**.
3. Scroll down and click **Open Anyway**.
4. Enter your Mac password and click **Open**.

If the Mac asks to use your **Documents** folder, click **Allow**. That is where your contacts are saved.

---

## What it does

A simple place to save the people you talk to.

- Save a name, email, phone, company, status, follow-up date, and notes about your conversation.
- Search your contacts.
- Click a contact to edit it. Right-click a contact to edit or delete it.
- Export your contacts to Excel or CSV.
- Choose Auto, Light, or Dark.

## Your contacts are private

- Your contacts are saved only on your Mac, in **Documents > Simple CRM**.
- Nothing is uploaded. There is no account.
- To see the file, click **File > Show Data File**.
- To move to a new Mac, copy the **Simple CRM** folder into Documents on the new Mac.

## Updates

When a new version is ready, the app shows an **Update now** button. Click it, and the app restarts on the new version. Your contacts stay the same.

## Shortcuts

| Do this | Press |
|---|---|
| New contact | ⌘N |
| Search | ⌘F |
| Save | ⌘Enter |
| Export to Excel | ⌘E |

---

<details>
<summary><b>For the developer</b></summary>

**Publish an update**

```sh
node scripts/set-version.mjs 1.0.1
git commit -am "Release v1.0.1"
git tag v1.0.1
git push --follow-tags
```

GitHub then builds the new version (about 10 minutes). Everyone gets the **Update now** button.

This needs the GitHub secret `TAURI_SIGNING_PRIVATE_KEY`. Keep a backup of that key. Without it, you cannot send updates.

**Run it on your own Mac**

Install Xcode tools (`xcode-select --install`), [Rust](https://rustup.rs), and Node.js. Then:

```sh
npm install
npm run dev
```

Built with [Tauri](https://tauri.app).

</details>

## License

[MIT](LICENSE)
