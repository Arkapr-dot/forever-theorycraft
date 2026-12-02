"""Print the release version after checking the desktop package manifests."""
import json
import re
import tomllib
from pathlib import Path


def main():
    tauri = json.loads(Path("src-tauri/tauri.conf.json").read_text())
    version = tauri["version"]
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", version):
        raise SystemExit(f"Expected a stable three-part desktop version, found {version!r}")

    workspace = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]
    host = tomllib.loads(Path("src-tauri/Cargo.toml").read_text())["package"]
    host_version = host["version"]
    if host_version == {"workspace": True}:
        host_version = workspace["version"]
    lock = json.loads(Path("package-lock.json").read_text())
    manifests = {
        "Cargo.toml workspace": workspace["version"],
        "src-tauri/Cargo.toml package": host_version,
        "package.json": json.loads(Path("package.json").read_text())["version"],
        "package-lock.json": lock["version"],
        "package-lock.json root package": lock["packages"][""]["version"],
    }
    for source, value in manifests.items():
        if value != version:
            raise SystemExit(f"{source} has {value!r}, expected {version} from Tauri")
    print(version)


if __name__ == "__main__":
    main()
