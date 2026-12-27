#!/usr/bin/env python3
"""Deterministic, standalone source archive for finite-word-study."""
import gzip
import io
import pathlib
import sys
import tarfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
FILES = (
    "crates/fivefold-core/src/word_study.rs",
    "docs/research/finite-word-study.md",
    "research/finite-word-study/main.rs",
    "research/finite-word-study/acceptance.py",
    "research/finite-word-study/package.py",
)

def build():
    out = io.BytesIO()
    with gzip.GzipFile(filename="", mode="wb", fileobj=out, mtime=0) as compressed:
        with tarfile.open(fileobj=compressed, mode="w", format=tarfile.USTAR_FORMAT) as archive:
            for name in sorted(FILES):
                data = (ROOT / name).read_bytes()
                info = tarfile.TarInfo(name)
                info.size = len(data)
                info.mode = 0o644
                info.mtime = 0
                info.uid = info.gid = 0
                info.uname = info.gname = ""
                archive.addfile(info, io.BytesIO(data))
    return out.getvalue()

if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1] in ("-h", "--help"):
        print("usage: package.py OUTPUT.tar.gz")
        raise SystemExit(0)
    if len(sys.argv) != 2 or sys.argv[1].startswith("-"):
        raise SystemExit("usage: package.py OUTPUT.tar.gz")
    pathlib.Path(sys.argv[1]).write_bytes(build())
