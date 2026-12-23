#!/usr/bin/env python3
"""Parse a v* tag into release metadata for the release workflow.

Writes to $GITHUB_OUTPUT:
  version_name   tag without the leading v (e.g. 1.1.0, 1.1.0-beta.1)
  version_code   monotonically increasing integer (see scheme below)
  prerelease     true/false

versionCode scheme: MAJOR*10000 + MINOR*100 + PATCH.
Prereleases of X.Y.Z get base-10+N (N = the first number in the pre-release
label, 0-9), so they sort below the final X.Y.Z and above X.Y.(Z-1)+10.
"""
import os
import re
import sys

tag = os.environ.get("GITHUB_REF_NAME", "")
m = re.fullmatch(r"v(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?", tag)
if not m:
    print(f"::error::tag {tag!r} is not vMAJOR.MINOR.PATCH[-prerelease]", file=sys.stderr)
    sys.exit(1)

major, minor, patch, pre = int(m[1]), int(m[2]), int(m[3]), m[4]
base = major * 10000 + minor * 100 + patch

if pre:
    n = re.search(r"\d+", pre)
    code = base - 10 + min(int(n.group()) if n else 0, 9)
    prerelease = "true"
else:
    code = base
    prerelease = "false"

out = os.environ.get("GITHUB_OUTPUT", "/dev/stdout")
with open(out, "a") as f:
    f.write(f"version_name={tag[1:]}\n")
    f.write(f"version_code={code}\n")
    f.write(f"prerelease={prerelease}\n")
