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
AUTHORS = {"Timon Vonk": "https://github.com/timonv", "Bosun.ai": "https://github.com/bosun-ai"}
LICENSE = (ROOT / "LICENSE").read_text().strip()


def readme(language: str, content: str) -> None:
    base = ROOT if language == "rust" else ROOT / "bindings" / language
    expected = (base / "README.md").read_text(encoding="utf-8")
    for author, url in AUTHORS.items():
        assert f"[{author}]({url})" in content, f"{language} README missing {author}"
    assert expected.strip() == content.replace("\r\n", "\n").strip(), f"stale {language} README"


def python_metadata(content: bytes) -> None:
    metadata = message_from_string(content.decode("utf-8"))
    assert set(name.strip() for name in metadata.get("Author", "").split(",")) == AUTHORS.keys()
    readme("python", metadata.get_payload())


def guides(read, prefix: str) -> None:
    for guide in (ROOT / "docs").glob("*.md"):
        text = read(f"{prefix}/guides/{guide.name}").decode("utf-8").replace("\r\n", "\n")
        assert text == guide.read_text(encoding="utf-8"), f"stale {guide.name}"


def check(path: Path) -> None:
    if path.is_dir():
        readme("go", (path / "README.md").read_text(encoding="utf-8"))
        assert (path / "LICENSE").read_text().strip() == LICENSE
        print(f"Checked {path} (Go module)")
        return
    if path.suffix == ".whl":
        with zipfile.ZipFile(path) as wheel:
            files = wheel.namelist()
            assert "graaf_lang/py.typed" in files
            python = ROOT / "bindings/python"
            for module in (python / "graaf_lang").rglob("*.py"):
                assert module.relative_to(python).as_posix() in files, module
            assert "graaf_lang/codegen/api.py" in files
            assert "graaf_lang/codegen/models.py" in files
            guides(wheel.read, "graaf_lang")
            python_metadata(wheel.read(f"graaf_lang-{VERSION}.dist-info/METADATA"))
            license_text = wheel.read(f"graaf_lang-{VERSION}.dist-info/licenses/LICENSE")
    elif path.suffix == ".gem":
        assert path.name == f"graaf-lang-{VERSION}.gem"
        with tarfile.open(path) as gem:
            data = gem.extractfile("data.tar.gz").read()
        with tarfile.open(fileobj=BytesIO(data), mode="r:gz") as archive:
            files = archive.getnames()
            ruby = ROOT / "bindings/ruby"
            for module in (ruby / "lib").rglob("*.rb"):
                assert module.relative_to(ruby).as_posix() in files, module
            for item in ("lib/graaf/graaf.wasm", "lib/graaf/codegen/api.rb",
                         "sig/codegen/api.rbs", "sig/graaf.rbs", "README.md"):
                assert item in files, item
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
                assert package["name"] == "@bosun-ai/graaf-lang" and package["version"] == VERSION
                assert package["publishConfig"]["access"] == "public"
                people = [package["author"], *package["contributors"]]
                assert {person["name"]: person["url"] for person in people} == AUTHORS
                dist = "package/dist"
                assert f"{dist}/codegen/native_bg.wasm" in files
                assert f"{dist}/codegen/native.js" in files
                source = ROOT / "bindings/typescript/src"
                for module in source.rglob("*.ts"):
                    if not module.name.endswith(".d.ts"):
                        stem = module.relative_to(source).with_suffix("").as_posix()
                        assert f"{dist}/{stem}.js" in files, stem
                        assert f"{dist}/{stem}.d.ts" in files, stem
                assert f"{dist}/codegen/native.d.ts" not in files
                assert f"{dist}/native.js" not in files
                assert f"{dist}/api.js" not in files
                readme("typescript", archive.extractfile("package/README.md").read().decode("utf-8"))
                guides(lambda name: archive.extractfile(name).read(), "package/dist")
            elif path.suffix == ".crate":
                assert root.endswith(f"-{VERSION}")
                package = tomllib.load(archive.extractfile(f"{root}/Cargo.toml"))["package"]
                assert set(package["authors"]) == AUTHORS.keys(), root
                readme("rust", archive.extractfile(f"{root}/README.md").read().decode("utf-8"))
                if root == f"graaf-lang-{VERSION}":
                    for guide in ("CONTRIBUTING.md", "SECURITY.md", "docs/compatibility.md", "docs/differences.md", "docs/format.md"):
                        assert f"{root}/{guide}" in files
                    for proof in ("decisions.txt", "relations.txt", "analysis.txt", "differences.txt", "conjunctions.txt", "Graaf/Difference.lean", "Graaf/Conjunction.lean", "Graaf/Analysis.lean", "Graaf/Chain.lean", "Graaf/Relations.lean"):
                        assert f"{root}/proofs/{proof}" in files
                assert not any(name.endswith((".ts", ".go", ".wasm", ".py")) for name in files)
            else:
                assert root == f"graaf_lang-{VERSION}"
                python_metadata(archive.extractfile(f"{root}/PKG-INFO").read())
                for name in ("api.py", "models.py"):
                    assert f"{root}/bindings/python/graaf_lang/codegen/{name}" in files, name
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
