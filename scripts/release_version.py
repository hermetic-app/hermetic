"""Keep release manifests in sync with the root Cargo workspace version."""

import json
import re
import tomllib
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
VERSION_PATTERN = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+")
ROOT_LOCK_PACKAGES = {"hermetic-agent", "hermetic-core", "hermetic-engine", "hermetic-mcp", "hermetic-service-supervision", "hermetic-shell"}
TAURI_LOCK_PACKAGES = {"hermetic-desktop", "hermetic-service-supervision"}
LOCK_RECORD = re.compile(r'(?m)^(\[\[package\]\]\nname = "([^"]+)"\nversion = ")[^"]+("$)')


def release_version(root: Path = ROOT) -> str:
    version = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    if not VERSION_PATTERN.fullmatch(version):
        raise ValueError(f"Cargo.toml workspace.package.version must be major.minor.patch: {version}")
    return version


def manifest_versions(root: Path = ROOT) -> dict[str, str]:
    npm_lock = json.loads((root / "apps/tauri/package-lock.json").read_text())
    return {
        "apps/tauri/src-tauri/Cargo.toml": tomllib.loads((root / "apps/tauri/src-tauri/Cargo.toml").read_text())["package"]["version"],
        "apps/tauri/src-tauri/tauri.conf.json": json.loads((root / "apps/tauri/src-tauri/tauri.conf.json").read_text())["version"],
        "apps/tauri/package.json": json.loads((root / "apps/tauri/package.json").read_text())["version"],
        "apps/tauri/package-lock.json": npm_lock["version"],
        'apps/tauri/package-lock.json packages[""]': npm_lock["packages"][""]["version"],
    }


def lock_versions(root: Path = ROOT) -> dict[str, str]:
    result = {}
    for relative, names in (("Cargo.lock", ROOT_LOCK_PACKAGES), ("apps/tauri/src-tauri/Cargo.lock", TAURI_LOCK_PACKAGES)):
        packages = tomllib.loads((root / relative).read_text())["package"]
        found = {package["name"]: package["version"] for package in packages if package["name"] in names}
        if found.keys() != names:
            raise ValueError(f"{relative}: expected local packages {sorted(names)}, found {sorted(found)}")
        result.update({f"{relative} [{name}]": version for name, version in found.items()})
    return result


def check(root: Path = ROOT, tag: str | None = None) -> list[str]:
    version = release_version(root)
    errors = []
    if tag is not None:
        if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
            return ["expected a release tag like v1.2.3"]
        if tag != f"v{version}":
            errors.append(f"Cargo.toml: {version}; tag requires {tag[1:]}")
    for name, actual in (manifest_versions(root) | lock_versions(root)).items():
        if actual != version:
            errors.append(f"{name}: {actual}; workspace requires {version}")
    return errors


def update_json(path: Path, paths: list[tuple[list[str], int]], version: str) -> None:
    original = path.read_text()
    data = json.loads(original)
    rendered = original
    for key_path, indent in paths:
        value = data
        for key in key_path:
            value = value[key]
        if not VERSION_PATTERN.fullmatch(value):
            raise ValueError(f"{path}: invalid version at {key_path}: {value}")
        pattern = rf'(?m)^( {{{indent}}}"version": ")[^"]+("[,}}]$)'
        rendered, count = re.subn(pattern, rf"\g<1>{version}\g<2>", rendered, count=1)
        if count != 1:
            raise ValueError(f"{path}: missing version at {key_path}")
    json.loads(rendered)
    if rendered != original:
        path.write_text(rendered)


def update_lock(path: Path, names: set[str], version: str) -> None:
    found = set()

    def replace(match: re.Match[str]) -> str:
        name = match.group(2)
        if name not in names:
            return match.group(0)
        if name in found:
            raise ValueError(f"{path}: duplicate local package {name}")
        found.add(name)
        return f"{match.group(1)}{version}{match.group(3)}"

    original = path.read_text()
    rendered = LOCK_RECORD.sub(replace, original)
    if found != names:
        raise ValueError(f"{path}: expected local packages {sorted(names)}, found {sorted(found)}")
    if rendered != original:
        path.write_text(rendered)


def sync(root: Path = ROOT) -> str:
    version = release_version(root)
    cargo_path = root / "apps/tauri/src-tauri/Cargo.toml"
    original = cargo_path.read_text()
    rendered, count = re.subn(r'(?m)^(version = ")[^"]+("$)', rf"\g<1>{version}\g<2>", original, count=1)
    if count != 1:
        raise ValueError(f"{cargo_path}: missing package version")
    if rendered != original:
        cargo_path.write_text(rendered)
    update_json(root / "apps/tauri/src-tauri/tauri.conf.json", [(["version"], 2)], version)
    update_json(root / "apps/tauri/package.json", [(["version"], 2)], version)
    update_json(root / "apps/tauri/package-lock.json", [(["version"], 2), (["packages", "", "version"], 6)], version)
    update_lock(root / "Cargo.lock", ROOT_LOCK_PACKAGES, version)
    update_lock(root / "apps/tauri/src-tauri/Cargo.lock", TAURI_LOCK_PACKAGES, version)
    errors = check(root)
    if errors:
        raise ValueError("\n".join(errors))
    return version
