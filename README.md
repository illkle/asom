### anti social opinion manager

Local markdown based alternative to Goodreads, Letterboxd, Backloggd etc.

Tracking your opinions about diffrerent things is not only fun but also helps with understanding youself. However all current solutons(mentioned above) tend to lock you into their system and focus on social discovery hence this app.

### Installing on macOS (Apple silicon)

Download the `.dmg` from [GitHub Releases](https://github.com/illkle/asom/releases/latest), drag asom to Applications, and open it. The app uses an ad-hoc signature and isn't notarized by Apple, so macOS may block the first launch.

If you trust the download and macOS says it can't verify the developer, go to **System Settings → Privacy & Security**, click **Open Anyway** for asom, and confirm. See [Apple's instructions](https://support.apple.com/en-us/102445) for details.

### Updates

Click the version at the bottom of the sidebar and select **Stable** or **Canary**. The app remembers your choice on this device. Click **Install and restart** to apply the offered version. Returning to Stable can install an older build.

- **Stable** is the default for regular installations. To publish from `main`, open [Actions → Release](https://github.com/illkle/asom/actions/workflows/build.yaml), select **Run workflow**, choose **stable** and optionally enter release notes. The workflow increments the latest stable patch version.
- **Canary** checks `main` at 00:17 and 12:17 UTC. It skips commits already published to Canary. A manual Canary run uses the same check. Builds are GitHub prereleases with a separate updater manifest on the `canary` branch.

Both channels use the same Tauri signing key. Keep it when changing macOS signing or rotating other credentials.

### How It Works

- asom makes a folder on your computer(probably inside of some cloud folder i.e Dropbox\iCloud Drive). If you already use some markdown based app it can be stored inside your notes folder.
- Inside the asom folder you create subfolders with different schemas.yaml that suit your needs
- Schema is a file that defines what properties exist on each record inside. For example for book that would be author, title, year, read dates, rating, etc.
- Then each record(book\movie\whatever) is a separate markdown file. Attributes defined in schema are stored in frontmatter. asom provides a UI to view, search and edit those files

### Obsidian

This app is working, but nevertheless a toy made by one person as a practice, not as a product. Realistically you should probably use [Obsidian](https://obsidian.md/) [Bases](https://help.obsidian.md/bases), it's production ready, has huge community and dedicated full time developers.

### Current state

updated: 10 october 2025

No major stuff planed, will try to fix bugs add more tests and maybe some minor tweaks in my spare time.
