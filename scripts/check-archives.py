"""Check the license, version and package boundaries on built archives."""

import json
from pathlib import Path
import sys
import tarfile
import tomllib
import zipfile


ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
LICENSE = (ROOT / "LICENSE").read_text().strip()


def check(path: Path) -> None:
    if path.suffix == ".whl":
        with zipfile.ZipFile(path) as wheel:
            files = wheel.namelist()
            assert "graaf_lang/py.typed" in files
            license_text = wheel.read(f"graaf_lang-{VERSION}.dist-info/licenses/LICENSE")
    else:
        with tarfile.open(path) as archive:
            files = archive.getnames()
            root = files[0].split("/")[0]
            license_text = archive.extractfile(f"{root}/LICENSE").read()
            if path.suffix == ".tgz":
                package = json.load(archive.extractfile("package/package.json"))
                assert package["name"] == "graaf-lang" and package["version"] == VERSION
                assert "package/dist/native_bg.wasm" in files
                assert "package/dist/index.d.ts" in files
            elif path.suffix == ".crate":
                assert root.endswith(f"-{VERSION}")
                if root == f"graaf-lang-{VERSION}":
                    for guide in ("CONTRIBUTING.md", "SECURITY.md", "docs/compatibility.md", "docs/differences.md", "docs/format.md"):
                        assert f"{root}/{guide}" in files
                    for proof in ("decisions.txt", "relations.txt", "analysis.txt", "differences.txt", "conjunctions.txt", "Graaf/Difference.lean", "Graaf/Conjunction.lean", "Graaf/Analysis.lean", "Graaf/Chain.lean", "Graaf/Relations.lean"):
                        assert f"{root}/proofs/{proof}" in files
                assert not any(name.endswith((".ts", ".go", ".wasm", ".py")) for name in files)
            else:
                assert root == f"graaf_lang-{VERSION}"
                assert not any("/bindings/go/" in name or "/bindings/typescript/" in name for name in files)
    assert license_text.decode("utf-8").replace("\r\n", "\n").strip() == LICENSE
    assert not any("/node_modules/" in name or "/__pycache__/" in name for name in files)
    print(f"Checked {path} ({len(files)} entries)")


if len(sys.argv) < 2:
    raise SystemExit("Pass at least one archive path")
for argument in sys.argv[1:]:
    check(Path(argument))
