"""Pack existing x86-64 release builds. Python 3.11+, git; NSIS 3 for Windows."""

import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def payload(platform, bin_dir):
    files = {"LICENSE": ROOT / "LICENSE"}
    for font in ("Nunito", "Manrope"):
        name = font + "-OFL.txt"
        files["licenses/" + name] = ROOT / "crates/momo-app/fonts" / name
    for prog in ("momo", "momo-app"):
        name = prog + (".exe" if platform == "windows" else "")
        files[name] = bin_dir / name
    if platform == "windows":
        files["momo.ico"] = ROOT / "crates/momo-app/assets/momo.ico"
    if platform == "linux":
        files["install-linux.sh"] = ROOT / "packaging/install-linux.sh"
        tracked = (
            subprocess.check_output(
                ["git", "ls-files", "-z", "plasmoid", "integrations"], cwd=ROOT
            )
            .decode()
            .split("\0")
        )
        screenshots = re.findall(
            r"docs/screenshots/[a-z0-9_-]+\.png",
            (ROOT / "README.md").read_text(encoding="utf8"),
        )
        for name in [
            "README.md",
            "crates/momo-app/assets/momo-light.svg",
            "crates/momo-app/assets/momo-dark.svg",
            "plasmoid/contents/icons/momo.svg",
            "qml-plugin/qmldir",
            "qml-plugin/libmomoqml.so",
            *tracked,
            *screenshots,
        ]:
            if name:
                files[name] = ROOT / name
        if (
            "plasmoid/metadata.json" not in files
            or "integrations/desktop/momo-app.desktop" not in files
        ):
            raise ValueError("Incomplete desktop integration sources")
    for name, path in files.items():
        if path.is_symlink() or not path.is_file() or not path.stat().st_size:
            raise ValueError(f"Missing or unsafe release input: {path}")
        if name in ("momo", "momo-app") and not os.access(path, os.X_OK):
            raise ValueError(f"Not executable: {path}")
    return files


def pack(platform, bin_dir, stage):
    files = payload(platform, bin_dir)
    name = f"momo-{platform}-x86_64"
    if platform == "windows":
        archive = stage / (name + ".zip")
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as out:
            for key, source in files.items():
                out.write(source, key)
                (stage / key).parent.mkdir(exist_ok=True)
                shutil.copyfile(source, stage / key)
        with zipfile.ZipFile(archive) as check:
            if set(check.namelist()) != set(files) or any(
                check.read(k) != v.read_bytes() for k, v in files.items()
            ):
                raise ValueError("ZIP verification failed")
        version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"][
            "package"
        ]["version"]
        match = re.fullmatch(r"([0-9]+[.][0-9]+[.][0-9]+)(?:-rc\.([1-9][0-9]*))?", version)
        if not match or int(match[2] or 0) >= 65535:
            raise ValueError("Expected major.minor.patch or major.minor.patch-rc.N")
        # Windows resources require four integers. Sort stable above all RCs.
        numeric = match[1] + "." + (match[2] or "65535")
        shutil.copyfile(ROOT / "packaging/momo.nsi", stage / "momo.nsi")
        flag = "/" if os.name == "nt" else "-"
        subprocess.run(
            [
                os.environ.get("MAKENSIS", "makensis"),
                flag + "WX",
                flag + "V2",
                flag + "DVERSION=" + version,
                flag + "DNUMERIC_VERSION=" + numeric,
                "momo.nsi",
            ],
            cwd=stage,
            check=True,
        )
        return [archive, stage / "momo-setup-x86_64.exe"]
    archive = stage / (name + ".tar.gz")
    with tarfile.open(archive, "w:gz") as out:
        for key, source in files.items():
            info = out.gettarinfo(str(source), arcname=name + "/" + key)
            info.uid = info.gid = 0
            info.uname = info.gname = "root"
            info.mode = (
                0o755 if key in ("momo", "momo-app", "install-linux.sh") else 0o644
            )
            with source.open("rb") as stream:
                out.addfile(info, stream)
    with tarfile.open(archive) as check:
        if set(check.getnames()) != {name + "/" + k for k in files} or any(
            check.extractfile(name + "/" + k).read() != v.read_bytes()
            for k, v in files.items()
        ):
            raise ValueError("Tar verification failed")
    return [archive]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=["linux", "windows"])
    parser.add_argument("--bin-dir", type=Path, default=ROOT / "target/release")
    args = parser.parse_args()
    dest = args.bin_dir.resolve(strict=True)
    with tempfile.TemporaryDirectory(dir=dest) as tmp:
        artifacts = pack(args.platform, dest, Path(tmp))
        sums = Path(tmp) / f"SHA256SUMS-{args.platform}"
        sums.write_bytes(
            "".join(
                f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n"
                for p in artifacts
            ).encode()
        )
        for p in [*artifacts, sums]:
            print(p.replace(dest / p.name))


if __name__ == "__main__":
    main()
