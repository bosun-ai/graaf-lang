"""Check what readers see and install from each package registry."""

from email import message_from_string
from io import BytesIO
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tomllib
import zipfile


ROOT = Path(__file__).resolve().parents[1]
WORKSPACE = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]
VERSION = WORKSPACE["version"]
REPO = WORKSPACE["repository"]
INTRO = (ROOT / "src/intro.md").read_text(encoding="utf-8").strip()
AUTHORS = {"Timon Vonk": "https://github.com/timonv", "Bosun.ai": "https://github.com/bosun-ai"}
LICENSE = (ROOT / "LICENSE").read_text().strip()


def readme(language: str, content: str) -> None:
    base = ROOT if language == "rust" else ROOT / "bindings" / language
    expected = (base / "README.md").read_text(encoding="utf-8")
    content = content.replace("\r\n", "\n")
    assert content.partition("\n\n")[2].startswith(INTRO + "\n\n"), f"{language} README missing the shared introduction"
    for author, url in AUTHORS.items():
        assert f"[{author}]({url})" in content, f"{language} README missing {author}"
    assert expected.strip() == content.strip(), f"stale {language} README"


def python_metadata(content: bytes) -> None:
    metadata = message_from_string(content.decode("utf-8"))
    assert set(name.strip() for name in metadata.get("Author", "").split(",")) == AUTHORS.keys()
    assert metadata["Name"] == "graaf-lang" and metadata["Version"] == VERSION
    assert metadata["License-Expression"] == WORKSPACE["license"]
    assert metadata["Summary"] == WORKSPACE["description"], "PyPI summary differs from Cargo"
    assert set(metadata["Keywords"].split(",")) == set(WORKSPACE["keywords"])
    assert "Typing :: Typed" in metadata.get_all("Classifier")
    assert "Topic :: File Formats" in metadata.get_all("Classifier"), "Missing PyPI file format topic"
    urls = dict(item.split(", ", 1) for item in metadata.get_all("Project-URL"))
    assert urls.items() >= {
        **AUTHORS, "Homepage": f"{REPO}#readme", "Repository": REPO,
        "Documentation": f"{REPO}/blob/main/docs/bindings.md#python",
        "Issues": f"{REPO}/issues", "Changelog": f"{REPO}/blob/main/CHANGELOG.md",
    }.items()
    readme("python", metadata.get_payload())


def guides(read, prefix: str) -> None:
    for guide in (ROOT / "docs").glob("*.md"):
        text = read(f"{prefix}/guides/{guide.name}").decode("utf-8").replace("\r\n", "\n")
        assert text == guide.read_text(encoding="utf-8"), f"stale {guide.name}"


def check(path: Path) -> None:
    if path.is_dir():
        module, synopsis = subprocess.check_output(
            ["go", "list", "-f", "{{.ImportPath}}\n{{.Doc}}", "."], cwd=path, text=True,
        ).splitlines()
        assert module == f"{REPO.removeprefix('https://')}/bindings/go"
        assert synopsis.startswith("Package graaf "), f"unexpected Go package summary: {synopsis}"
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
                assert package["description"] == WORKSPACE["description"], "npm description differs from Cargo"
                assert set(package["keywords"]) == set(WORKSPACE["keywords"]), "npm keywords differ from Cargo"
                assert package["license"] == WORKSPACE["license"]
                assert package["homepage"] == f"{REPO}#readme"
                assert package["bugs"]["url"] == f"{REPO}/issues"
                assert package["repository"] == {
                    "type": "git", "url": f"git+{REPO}.git", "directory": "bindings/typescript",
                }
                people = [package["author"], *package["contributors"]]
                assert {person["name"]: person["url"] for person in people} == AUTHORS
                dist = "package/dist"
                grammar = ROOT / "grammars/graaf.tmLanguage.json"
                asset = package["exports"]["./textmate"].removeprefix("./")
                assert archive.extractfile(f"package/{asset}").read() == grammar.read_bytes()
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
                assert package["repository"] == REPO and package["license"] == WORKSPACE["license"], root
                assert {"graaf", "graph"} <= set(package.get("keywords", [])), f"{root} missing format keywords"
                assert package.get("categories"), f"{root} missing categories"
                if package["name"] == "graaf-lang":
                    assert package["description"] == WORKSPACE["description"]
                    assert package["keywords"] == WORKSPACE["keywords"]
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
