"""Check the license, version and package boundaries on built archives."""

from email import message_from_string
from io import BytesIO
import json
from pathlib import Path
import sys
import tarfile
import tomllib
import zipfile


ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
LICENSE = (ROOT / "LICENSE").read_text().strip()


def readme(language: str, content: str) -> None:
    expected = (ROOT / "bindings" / language / "README.md").read_text(encoding="utf-8")
    assert expected.strip() == content.replace("\r\n", "\n").strip(), f"stale {language} README"


def guides(read, prefix: str) -> None:
    for guide in (ROOT / "docs").glob("*.md"):
        text = read(f"{prefix}/guides/{guide.name}").decode("utf-8").replace("\r\n", "\n")
        assert text == guide.read_text(encoding="utf-8"), f"stale {guide.name}"


def check(path: Path) -> None:
    if path.suffix == ".whl":
        with zipfile.ZipFile(path) as wheel:
            files = wheel.namelist()
            assert "graaf_lang/py.typed" in files
            for module in (ROOT / "bindings/python/graaf_lang").glob("*.py"):
                assert f"graaf_lang/{module.name}" in files, module.name
            guides(wheel.read, "graaf_lang")
            metadata = wheel.read(f"graaf_lang-{VERSION}.dist-info/METADATA").decode("utf-8")
            readme("python", message_from_string(metadata).get_payload())
            license_text = wheel.read(f"graaf_lang-{VERSION}.dist-info/licenses/LICENSE")
    elif path.suffix == ".gem":
        assert path.name == f"graaf-lang-{VERSION}.gem"
        with tarfile.open(path) as gem:
            data = gem.extractfile("data.tar.gz").read()
        with tarfile.open(fileobj=BytesIO(data), mode="r:gz") as archive:
            files = archive.getnames()
            for module in (ROOT / "bindings/ruby/lib/graaf").glob("*.rb"):
                assert f"lib/graaf/{module.name}" in files, module.name
            for item in ("lib/graaf/graaf.wasm", "lib/graaf.rb",
                         "sig/api.rbs", "sig/graaf.rbs", "README.md"):
                assert item in files
            readme("ruby", archive.extractfile("README.md").read().decode("utf-8"))
            guides(lambda name: archive.extractfile(name.lstrip("/")).read(), "")
            license_text = archive.extractfile("LICENSE").read()
    else:
        with tarfile.open(path) as archive:
            files = archive.getnames()
            root = files[0].split("/")[0]
            license_text = archive.extractfile(f"{root}/LICENSE").read()
            if path.suffix == ".tgz":
                package = json.load(archive.extractfile("package/package.json"))
                assert package["name"] == "graaf-lang" and package["version"] == VERSION
                assert "package/dist/native_bg.wasm" in files
                for module in (ROOT / "bindings/typescript/src").glob("*.ts"):
                    if not module.name.endswith(".d.ts"):
                        assert f"package/dist/{module.stem}.js" in files, module.name
                        assert f"package/dist/{module.stem}.d.ts" in files, module.name
                assert "package/dist/native.d.ts" not in files
                readme("typescript", archive.extractfile("package/README.md").read().decode("utf-8"))
                guides(lambda name: archive.extractfile(name).read(), "package/dist")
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
                readme("python", archive.extractfile(f"{root}/bindings/python/README.md").read().decode("utf-8"))
                for guide in (ROOT / "docs").glob("*.md"):
                    actual = archive.extractfile(f"{root}/docs/{guide.name}").read().decode("utf-8")
                    assert actual.replace("\r\n", "\n") == guide.read_text(encoding="utf-8")
                for other in ("go", "ruby", "typescript"):
                    assert not any(f"/bindings/{other}/" in name for name in files)
    assert license_text.decode("utf-8").replace("\r\n", "\n").strip() == LICENSE
    assert not any("/node_modules/" in name or "/__pycache__/" in name for name in files)
    print(f"Checked {path} ({len(files)} entries)")


if len(sys.argv) < 2:
    raise SystemExit("Pass at least one archive path")
for argument in sys.argv[1:]:
    check(Path(argument))
