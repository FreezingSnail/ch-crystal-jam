#!/usr/bin/env python3
"""Verify a Coreward cart (.chgame) without firmware toolchains.

Usage: python3 web/verify_cart.py <cart.chgame>

Opens the ZIP, parses info.json requiring a single 'coreward' game with
both rev0 and rev1 binaries, builds the expected device pack in memory
via node (buildDeviceArtifacts) with no file writes, and searches for
the pack bytes by content in both declared binaries.
"""
import json
import subprocess
import sys
import zipfile
from pathlib import Path

EXPECTED_REVISIONS = {"rev0", "rev1"}
GAME_ID = "coreward"


def fail(message):
    print(f"verify_cart: error: {message}", file=sys.stderr)
    return 1


def repo_root():
    # web/verify_cart.py -> repo root is parent of web/
    return Path(__file__).resolve().parent.parent


def expected_pack(root):
    script = (
        "const m=require('./shared/campaign/export-device-pack.js');"
        "const a=m.buildDeviceArtifacts(m.DEFAULT_ROOT);"
        "process.stdout.write(a.binary);"
    )
    result = subprocess.run(
        ["node", "-e", script],
        cwd=str(root),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if result.returncode != 0:
        raise RuntimeError(
            "failed to build expected device pack via node: "
            + result.stderr.decode("utf-8", "replace").strip()
        )
    if not result.stdout:
        raise RuntimeError("expected device pack is empty")
    return result.stdout


def verify(cart_path, root=None):
    root = root or repo_root()
    cart_path = Path(cart_path)
    if not cart_path.is_file():
        return fail(f"cart not found: {cart_path}")
    try:
        archive = zipfile.ZipFile(cart_path)
    except (zipfile.BadZipFile, OSError) as exc:
        return fail(f"cannot open cart as zip: {exc}")
    with archive:
        names = archive.namelist()
        if "info.json" not in names:
            return fail("cart missing info.json")
        try:
            info = json.loads(archive.read("info.json").decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            return fail(f"info.json is not valid JSON: {exc}")
        if not isinstance(info, dict):
            return fail("info.json must be a JSON object")
        if info.get("schemaVersion") != 1:
            return fail(f"schemaVersion must be 1, got {info.get('schemaVersion')!r}")
        if not info.get("title"):
            return fail("info.json missing title")
        games = info.get("games")
        if not isinstance(games, list) or not games:
            return fail("info.json missing games list")
        ids = [g.get("id") if isinstance(g, dict) else None for g in games]
        if len(ids) != len(set(ids)):
            return fail(f"duplicate game ids in info.json: {ids}")
        coreward = [g for g in games if isinstance(g, dict) and g.get("id") == GAME_ID]
        if len(coreward) != 1:
            return fail(f"expected exactly one game with id '{GAME_ID}', found {len(coreward)}")
        game = coreward[0]
        for scope, entry in (("cart", info), ("game", game)):
            for field in ("author", "description"):
                value = entry.get(field)
                if not isinstance(value, str) or not value.strip():
                    return fail(f"{scope} missing jam field {field}")
        binaries = game.get("binaries")
        if not isinstance(binaries, list) or not binaries:
            return fail(f"game '{GAME_ID}' missing binaries list")
        devices = []
        filenames = []
        declared = {}
        for entry in binaries:
            if not isinstance(entry, dict):
                return fail("binary entry must be an object")
            device = entry.get("device")
            filename = entry.get("filename")
            if not device or not filename:
                return fail(f"binary entry missing device/filename: {entry!r}")
            devices.append(device)
            filenames.append(filename)
            declared[device] = filename
        if len(devices) != len(set(devices)):
            return fail(f"duplicate target revisions: {devices}")
        if len(filenames) != len(set(filenames)):
            return fail(f"duplicate binary filenames: {filenames}")
        unknown = set(devices) - EXPECTED_REVISIONS
        if unknown:
            return fail(f"unknown target revisions: {sorted(unknown)}")
        missing = EXPECTED_REVISIONS - set(devices)
        if missing:
            return fail(f"missing target revisions: {sorted(missing)}")
        # Resolve each declared binary inside the zip.
        contents = {}
        for device in sorted(EXPECTED_REVISIONS):
            filename = declared[device]
            if filename not in names:
                return fail(f"declared binary for {device} missing in cart: {filename}")
            data = archive.read(filename)
            if not data:
                return fail(f"declared binary for {device} is empty: {filename}")
            if len(data) > 50432:
                return fail(f"{device} exceeds the 50,432-byte limit for games with saves")
            contents[device] = data
        menu = info.get("menu", {})
        if not isinstance(menu, dict) or "cover" in menu or "menu/puzzle.png" in names:
            return fail("unexpected menu cover or gameplay image")
        expected = "coreward/cart.png"
        if game.get("cartImage") != expected or names.count(expected) != 1:
            return fail(f"expected one declared picture at {expected}")
        if archive.read(expected) != (root / "CHCrystalJam/docs/cart.png").read_bytes():
            return fail("cart image differs from Coreward box art")
    try:
        pack = expected_pack(root)
    except RuntimeError as exc:
        return fail(str(exc))
    offsets = {}
    for device in sorted(EXPECTED_REVISIONS):
        offset = contents[device].find(pack)
        if offset < 0:
            return fail(
                f"expected device pack ({len(pack)} bytes) not found in {device} binary"
            )
        offsets[device] = offset
    print(
        f"verify_cart: OK {cart_path} title={info.get('title')!r} "
        f"pack={len(pack)} bytes rev0 offset={offsets['rev0']} rev1 offset={offsets['rev1']}"
    )
    return 0


def main(argv):
    if len(argv) != 2:
        print("usage: python3 web/verify_cart.py <cart.chgame>", file=sys.stderr)
        return 2
    return verify(argv[1])


if __name__ == "__main__":
    sys.exit(main(sys.argv))
