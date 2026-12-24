# Releases and the in-app update system

This repository ships releases through a fully automated, tag-based pipeline.
Nobody builds APKs locally; nobody bumps version numbers by hand.

## Cutting a release

```bash
git tag -a v1.1.0 -m "Short summary of what changed"
git push origin v1.1.0
```

Pushing a `v*` tag triggers [`.github/workflows/release.yml`](../.github/workflows/release.yml),
which:

1. Parses the tag (`.github/scripts/parse_tag.py`): `version_name` is the tag
   without the `v`; `version_code` is `MAJOR*10000 + MINOR*100 + PATCH`
   (prereleases get `base-10+N`, so `v1.1.0-beta.1` → 10091 < 10100 =
   `v1.1.0` final, keeping the ordering Android requires).
2. Builds the release APK with Gradle, stamping the tag's
   version name/code into the APK via the `androidVersionName` /
   `androidVersionCode` Gradle properties.
3. Publishes a GitHub release with [`softprops/action-gh-release@v2`](https://github.com/softprops/action-gh-release)
   containing the APK (`reVC-android-vX.Y.Z.apk`), its `.sha256`, and
   `revc_update.json`.
4. Commits `revc_update.json` to the **`update-feed`** branch, which is what
   the in-app updater reads.

The tag message becomes the release notes (the in-app card shows the first
~600 characters; the full text lives on the release page).

### Signing

In-app updates only install **over an APK signed with the same key**. Debug
keystore builds differ on every machine, so real releases must use one stable
key. One was generated once (2026-12-24) with the owner's identity:

```text
alias       revc-release
certificate CN=AL Zami Rohan, OU=reVC Android, O=RohanDaCoder, C=BD
key         RSA 2048, valid until 2054 (10000 days)
SHA-256     AF:6E:3A:FA:29:EF:B6:BE:99:27:FE:47:FD:EB:7D:64:A6:65:85:88:A1:28:40:C9:69:7A:36:11:14:4C:16:F2
```

The repository secrets (Settings → Secrets and variables → Actions) are set
up and the workflow picks them up automatically:

| Secret | Value |
| --- | --- |
| `ANDROID_KEYSTORE_BASE64` | `base64 -w0 revc-release.keystore` output |
| `ANDROID_KEYSTORE_PASSWORD` | the keystore password |
| `ANDROID_KEY_ALIAS` | `revc-release` |
| `ANDROID_KEY_PASSWORD` | the key password |

The keystore itself lives only in the owner's backup (never in this
repository); losing it means future releases cannot install as updates
over already-installed builds.

## The update feed: `revc_update.json`

The workflow writes this file to the `update-feed` branch:

```json
{
  "version":     "1.1.0",
  "versionCode": 10100,
  "apkUrl":      "https://github.com/RohanDaCoder/reVC-android-reborn/releases/download/v1.1.0/reVC-android-v1.1.0.apk",
  "sha256":      "…",
  "size":        12345678,
  "releaseUrl":  "https://github.com/RohanDaCoder/reVC-android-reborn/releases/tag/v1.1.0",
  "notes":       "…",
  "timestamp":   "2026-12-23T14:00:00Z"
}
```

The app fetches it from two mirrors, in order
(`com.revc.game.update.UpdateChecker`):

1. `https://cdn.jsdelivr.net/gh/RohanDaCoder/reVC-android-reborn@update-feed/revc_update.json`
   — jsDelivr's CDN, effectively no rate limits (note: for branch references
   it caches up to ~12h, so a freshly published feed may briefly serve the
   previous version — the raw fallback below is always current)
2. `https://raw.githubusercontent.com/RohanDaCoder/reVC-android-reborn/update-feed/revc_update.json`
   — the source of truth

### Why this beats hitting the GitHub API

* The manifest URL is a **plain file download**, not an API call — no
  60-requests-per-hour unauthenticated API quota to hit.
* The `apkUrl` inside the manifest points **directly at the release asset**
  (`releases/download/…`), which is again a plain download with no API
  involvement.
* The CDN mirror absorbs the vast majority of checks, so even
  `raw.githubusercontent.com`'s milder limits are rarely touched.

## In-app update flow

`MainActivity` performs a quiet check on open. If `versionCode` in the feed
is higher than the installed app's:

* an update card appears (version, notes, **Download & install** button);
* tapping it downloads the APK with the system `DownloadManager` (with a
  notification) into the app-scoped `Download` dir — no storage permission
  needed;
* the download is verified against the manifest's `sha256` and deleted on
  mismatch;
* the verified APK is handed to the package installer via `FileProvider`
  (needs the one-time "install unknown apps" allowance on Android 8+,
  `REQUEST_INSTALL_PACKAGES` is declared in the manifest).

Update checks stay quiet: "up to date" and transient network failures show
nothing on the launcher.
