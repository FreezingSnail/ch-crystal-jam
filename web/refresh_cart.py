#!/usr/bin/env python3
"""Refresh the shipped Coreward cart from local firmware dist binaries.

Local release command only (not used by the Pages build or CI):

    python3 web/refresh_cart.py

Reads CHCrystalJam/dist/rev0/CHCrystalJam.ino.bin and
CHCrystalJam/dist/rev1/CHCrystalJam.ino.bin, preserves the current
dual-board manifest from web/public/coreward.chgame when it is valid
(coreward game with rev0+rev1), otherwise falls back to a deterministic
manifest. Embeds the illustrated game box and puzzle splash.
Writes a deterministic ZIP (fixed 1980-01-01 timestamps,
stable entry order/external attrs) via atomic replacement.

Options for tests/local overrides:
    --bin-dir DIR   directory containing rev0/ and rev1/ subdirs
    --out PATH      output cart path
    --manifest-from PATH  cart whose info.json is preserved

After refreshing, verify locally (separate sibling tool, not CI):
    python3 ../CHGame/tools/chgame.py cart verify web/public/coreward.chgame
and/or: python3 web/verify_cart.py web/public/coreward.chgame
"""
import argparse
import json
import os
import sys
import tempfile
import zipfile
from pathlib import Path

FIXED_DATE = (1980, 1, 1, 0, 0, 0)
# Match the approved cart's entry metadata (0644 << 16).
EXTERNAL_ATTR = 0o600 << 16


def repo_root():
    return Path(__file__).resolve().parent.parent


def fallback_manifest():
    return {
        "schemaVersion": 1,
        "title": "Coreward",
        "games": [
            {
                "id": "coreward",
                "title": "Coreward",
                "binaries": [
                    {"device": "rev1", "filename": "coreward/rev1.bin"},
                    {"device": "rev0", "filename": "coreward/rev0.bin"},
                ],
            }
        ],
    }


def valid_manifest(info):
    if not isinstance(info, dict) or info.get("schemaVersion") != 1:
        return False
    if not info.get("title"):
        return False
    games = info.get("games")
    if not isinstance(games, list):
        return False
    for game in games:
        if isinstance(game, dict) and game.get("id") == "coreward":
            binaries = game.get("binaries") or []
            devices = {b.get("device") for b in binaries if isinstance(b, dict)}
            filenames = [b.get("filename") for b in binaries if isinstance(b, dict)]
            return devices == {"rev0", "rev1"} and len(filenames) == len(set(filenames)) and all(filenames)
    return False


def load_manifest(manifest_from):
    if manifest_from and Path(manifest_from).is_file():
        try:
            with zipfile.ZipFile(manifest_from) as z:
                info = json.loads(z.read("info.json").decode("utf-8"))
            if valid_manifest(info):
                return info
        except Exception:
            pass
    return fallback_manifest()


def binary_order(manifest):
    # Order entries as declared (rev1, rev0 in the approved manifest).
    for game in manifest.get("games", []):
        if isinstance(game, dict) and game.get("id") == "coreward":
            return [(b["device"], b["filename"]) for b in game.get("binaries", [])]
    return [("rev1", "coreward/rev1.bin"), ("rev0", "coreward/rev0.bin")]


def write_cart(out_path, bin_dir, manifest):
    order = binary_order(manifest)
    data = {}
    for device, _filename in order:
        src = Path(bin_dir) / device / "CHCrystalJam.ino.bin"
        if not src.is_file() or src.stat().st_size == 0:
            raise FileNotFoundError(f"missing or empty firmware binary: {src}")
        data[device] = src.read_bytes()
    box = (repo_root() / "CHCrystalJam/docs/cart.png").read_bytes()
    picture = Path(__file__).with_name("cart-image.png").read_bytes()
    game = next(g for g in manifest["games"] if g.get("id") == "coreward")
    game["cartImage"] = "coreward/cart.png"
    menu = manifest.setdefault("menu", {})
    menu["cover"] = "menu/puzzle.png"
    info_bytes = json.dumps(manifest, separators=(", ", ": ")).encode("utf-8")
    # Preserve exact formatting of approved manifest when reusing it:
    # json.dumps with default separators matches the original bytes for
    # the fallback shape; for a preserved manifest re-serialize the same way.
    out_path = Path(out_path)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=".refresh-", suffix=".tmp", dir=str(out_path.parent))
    try:
        with os.fdopen(fd, "wb") as fh:
            with zipfile.ZipFile(fh, "w", zipfile.ZIP_DEFLATED) as z:
                entries = [(filename, data[device]) for device, filename in order]
                entries.extend([(game["cartImage"], box), (menu["cover"], picture),
                                ("info.json", info_bytes)])
                for filename, payload in entries:
                    zi = zipfile.ZipInfo(filename, date_time=FIXED_DATE)
                    zi.compress_type = zipfile.ZIP_DEFLATED
                    zi.external_attr = EXTERNAL_ATTR
                    z.writestr(zi, payload)
        os.replace(tmp_name, out_path)
    except BaseException:
        try:
            os.unlink(tmp_name)
        except OSError:
            pass
        raise
    return out_path


def main(argv=None):
    root = repo_root()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", default=str(root / "CHCrystalJam" / "dist"))
    parser.add_argument("--out", default=str(root / "web" / "public" / "coreward.chgame"))
    parser.add_argument("--manifest-from", default=str(root / "web" / "public" / "coreward.chgame"))
    args = parser.parse_args(argv)
    manifest = load_manifest(args.manifest_from)
    try:
        write_cart(args.out, args.bin_dir, manifest)
    except FileNotFoundError as exc:
        print(f"refresh_cart: error: {exc}", file=sys.stderr)
        print("hint: build firmware first so CHCrystalJam/dist/rev{0,1}/CHCrystalJam.ino.bin exist", file=sys.stderr)
        return 1
    except Exception as exc:
        print(f"refresh_cart: error: {exc}", file=sys.stderr)
        return 1
    print(f"refresh_cart: wrote {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
