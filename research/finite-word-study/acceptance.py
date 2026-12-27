#!/usr/bin/env python3
"""Independent literal CLI acceptance, in current source and relocated package."""
import hashlib
import io
import itertools
from math import comb
import pathlib
import subprocess
import sys
import tarfile
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
MAIN = "research/finite-word-study/main.rs"
PACKAGE = "research/finite-word-study/package.py"
EXPECTED_NAMES = {
    "crates/fivefold-core/src/word_study.rs",
    "docs/research/finite-word-study.md",
    MAIN,
    "research/finite-word-study/acceptance.py",
    PACKAGE,
}

def check_cli(root, tmp):
    binary = tmp / "word-study"
    tests = tmp / "word-study-tests"
    subprocess.run(["rustc", "--edition=2021", "--test", str(root / MAIN), "-o", str(tests)], check=True)
    subprocess.run([str(tests)], check=True)
    subprocess.run(["rustc", "--edition=2021", str(root / MAIN), "-o", str(binary)], check=True)
    def cli(*args, input=None, reject=False):
        proc = subprocess.run([str(binary), *map(str, args)], input=input,
                              capture_output=True, text=True, timeout=10)
        if reject:
            assert proc.returncode == 2 and not proc.stdout, proc
        else:
            assert proc.returncode == 0, proc.stderr
        return proc.stdout
    controls = 0
    for alphabet, rules in [(2, []), (2, ["11"]), (3, ["01", "22"]), (3, ["2", "010"])]:
        pattern_arg = ",".join(rules) or "-"
        for n in range(6):
            words = ["".join(map(str, xs)) for xs in itertools.product(range(alphabet), repeat=n)]
            words = [w for w in words if not any(p in w for p in rules)]
            for d in range(alphabet):
                classes = [[w for w in words if w.count(str(d)) == k] for k in range(n+1)]
                expected = [len(c) for c in classes]
                assert cli("count", alphabet, pattern_arg, n, d).split() == list(map(str, expected))
                receipt = cli("certify", alphabet, pattern_arg, n, d)
                assert cli("verify", input=receipt).split() == list(map(str, expected))
                for k, members in enumerate(classes):
                    for ordinal in sorted({0, len(members)//2, len(members)-1}):
                        if not 0 <= ordinal < len(members):
                            continue
                        w = members[ordinal] or "-"
                        assert cli("unrank", alphabet, pattern_arg, n, d, k, ordinal).strip() == w
                        assert cli("rank", alphabet, pattern_arg, d, k, w).strip() == str(ordinal)
                        controls += 1
                    assert cli("unrank", alphabet, pattern_arg, n, d, k, len(members)).strip() == "none"
    assert controls == 360
    assert sum(map(int, cli("count", 4, "-", 60, 2).split())) == 4**60
    # Independent closed forms at the full length bound. A binary word
    # with k nonadjacent ones chooses k places after removing k-1 gaps.
    expected = [comb(61-k,k) if k <= 30 else 0 for k in range(61)]
    hard = cli("certify", 2, "11", 60, 1)
    assert list(map(int, cli("verify", input=hard).split())) == expected
    mass = comb(60,30) * 3**30
    for ordinal in (0, 1, mass//2, mass-1):
        w = cli("unrank", 4, "-", 60, 2, 30, ordinal).strip()
        assert len(w) == 60 and w.count("2") == 30
        assert cli("rank", 4, "-", 2, 30, w).strip() == str(ordinal)
    assert cli("unrank", 4, "-", 60, 2, 30, mass).strip() == "none"
    good = cli("certify", 2, "11", 4, 1)
    lines = good.splitlines()
    last = lines[-1].split()
    last[0] = str(int(last[0]) + 1)
    lines[-1] = " ".join(last)
    cli("verify", input="\n".join(lines)+"\n", reject=True)
    cli("verify", input=good+"\n", reject=True)
    cli("verify", input=good[:-1], reject=True)
    cli("verify", input="FINITE-WORD-CERTIFICATE-V1\n4 61 0 0\n", reject=True)
    cli("count", 2, "11", 61, 1, reject=True)
    assert cli("rank", 2, "11", 1, 2, "11").strip() == "none"
    print(f"[PASS] FINITE-WORD-CLI {controls} independent literal ordinal/certificate controls")

def main():
    with tempfile.TemporaryDirectory(prefix="finite-word-study-") as folder:
        tmp = pathlib.Path(folder)
        a, b = tmp / "a.tar.gz", tmp / "b.tar.gz"
        for p in (a, b):
            subprocess.run([sys.executable, str(ROOT / PACKAGE), str(p)], check=True)
        bytes_a = a.read_bytes()
        assert bytes_a == b.read_bytes()
        print("source archive sha256", hashlib.sha256(bytes_a).hexdigest(), "bytes", len(bytes_a))
        relocated = tmp / "relocated"
        relocated.mkdir()
        with tarfile.open(fileobj=io.BytesIO(bytes_a), mode="r:gz") as archive:
            members = archive.getmembers()
            assert len(members) == len(EXPECTED_NAMES)
            assert {m.name for m in members} == EXPECTED_NAMES and all(m.isfile() for m in members)
            for m in members:
                target = relocated / m.name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(archive.extractfile(m).read())
                assert target.read_bytes() == (ROOT / m.name).read_bytes()
        for root, name in [(ROOT, "source"), (relocated, "installed")]:
            work = tmp / name
            work.mkdir()
            check_cli(root, work)

if __name__ == "__main__":
    main()
