#!/usr/bin/env python3
"""Generate revc_update.json — the update-feed manifest consumed by the
in-app updater (com.revc.game.update).

Usage:
  generate_update_json.py <version_name> <version_code> <apk_name> \
      <apk_path> <release_url> <notes_file> <out_path>

The APK download URL is the release asset's browser_download_url, which is
known before the release exists (GitHub derives it from tag + file name).
That URL is a plain download -- no GitHub API involvement, no rate limits.
"""
import datetime
import hashlib
import json
import os
import sys


def main() -> None:
    (
        version_name,
        version_code,
        apk_name,
        apk_path,
        release_url,
        notes_path,
        out_path,
    ) = sys.argv[1:8]

    digest = hashlib.sha256()
    size = 0
    with open(apk_path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            digest.update(chunk)
            size += len(chunk)

    repo = os.environ.get("GITHUB_REPOSITORY", "RohanDaCoder/reVC-android-reborn")
    apk_url = f"https://github.com/{repo}/releases/download/v{version_name}/{apk_name}"

    notes = ""
    if notes_path and os.path.exists(notes_path):
        with open(notes_path, encoding="utf-8") as f:
            notes = f.read().strip()
    # The in-app card shows a short preview; the full notes live on the
    # release page.
    if len(notes) > 600:
        notes = notes[:600].rstrip() + "…"

    manifest = {
        "version": version_name,
        "versionCode": int(version_code),
        "apkUrl": apk_url,
        "sha256": digest.hexdigest(),
        "size": size,
        "releaseUrl": release_url,
        "notes": notes,
        "timestamp": datetime.datetime.now(datetime.timezone.utc).strftime(
            "%Y-%m-%dT%H:%M:%SZ"
        ),
    }

    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=2)
        f.write("\n")

    print(f"wrote {out_path} (apk {apk_name}, {size} bytes, sha256 {digest.hexdigest()[:12]}…)")


if __name__ == "__main__":
    main()
