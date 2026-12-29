# Releasing Graaf

The [source repository](https://github.com/bosun-ai/graaf-lang) is public. **Publishing is disabled.** The [release workflow](../.github/workflows/release.yml) is disabled in GitHub Actions and the repository variable `GRAAF_RELEASES` is set to `false`. Keep both controls in place until the owner approves a release.

## One version

[release-plz](https://release-plz.dev/docs/config) updates `workspace.package.version`, local Rust dependencies, `Cargo.lock` and a shared changelog. Every distribution uses that version. The Python build and Ruby gemspec take it from Cargo. CI sets the npm version in its build checkout before packing. Go tags use the module directory as a prefix.

| Destination | Package or tag | Contents |
| --- | --- | --- |
| crates.io | `graaf-lang` | Library imported as `graaf`, including derives |
| crates.io | `graaf-schema`, `graaf-contracts`, `graaf-core`, `graaf-derive`, `graaf-format` | The Rust dependencies of the reader |
| crates.io | `graaf-schemars`, `graaf-edit`, `graaf-analysis`, `graaf-diff`, `graaf-bindings` | Optional schema interop, editing, analysis, comparison and host registry |
| GitHub | `vX.Y.Z` | Release and shared changelog |
| PyPI | `graaf-lang` | Python source archive and CPython stable-ABI wheels |
| npm | `graaf-lang` | ESM, TypeScript declarations and WebAssembly |
| Go | `bindings/go/vX.Y.Z` | Go module containing the tested WASI binary |
| RubyGems | `graaf-lang` | Ruby module, RBS signatures and the tested WASI binary |

The [configuration](../release-plz.toml) uses Git tags to track the unpublished `graaf-packages` Cargo package. Changes to Python, TypeScript, Go or Ruby can therefore trigger a release PR even without a Rust library change. The benchmark crate stays out of the release. Cargo and the package checks use the MIT license at the repository root.

## Check without publishing

Run the [development checks](../AGENTS.md) and [binding tests](bindings.md). In a clean checkout, use a current stable Cargo that supports workspace packaging.

```sh
cargo package --workspace --locked --exclude graaf-benchmarks --exclude graaf-packages
python3 scripts/check-archives.py target/package/*.crate
python3 -m pip install --group generate
npm ci --ignore-scripts --prefix bindings/typescript
python3 scripts/bindings/generate.py --check
cargo publish --workspace --locked --dry-run
actionlint
zizmor --offline .github/workflows
```

The archive check uses Python 3.11+. Run the dry run for an unpublished version. Cargo can verify local packages together before any exist on the registry. A single-crate dry run can fail to resolve an unpublished dependency.

[CI](../.github/workflows/ci.yml) runs for pull requests. It checks graph rules, Lean proofs, feature isolation and both Criterion suites. It installs and runs the Python wheels and source archive, packs and installs npm in a separate directory, runs Go's race detector and tests the installed Ruby gem and its RBS signatures. It also checks the [generated interfaces](bindings.md#regenerate-the-packages), runs the README examples and compares the packaged guides with `docs/`. Pull requests test the packages locally on the runner. Only release runs with `GRAAF_RELEASES=true` upload artifacts for the publishing jobs.

The wheel targets are Linux x86-64 and Arm64, macOS universal2, and Windows x86-64. Other compatible platforms can build from the Python source distribution with Rust installed. The minimum stable ABI is CPython 3.10. Free-threaded Python wheels are outside this matrix.

## Before changing visibility

Review all reachable commits, branch names, tags, examples and artifacts for private data. Run `gitleaks git --log-opts=--all --redact`. Review the findings privately and rotate any exposed credentials. A clean pattern scan cannot establish that the history contains no confidential information. Check links, contributor attribution, [reporting instructions](../SECURITY.md), a working private contact channel and [compatibility](compatibility.md). Changing visibility and enabling publication are separate owner decisions. Do not use a release run to test visibility.

## First release checklist

1. Confirm ownership and availability of every name, the package contents and the decision to publish publicly. Review the [MIT license](../LICENSE).
2. Allow the release bot to create pull requests and write release branches. GitHub's built-in token needs the repository setting for creating pull requests. A narrowly scoped `RELEASE_PLZ_TOKEN` can be used for release PRs when normal PR events or branch rules need a separate bot. See the [release-plz GitHub setup](https://release-plz.dev/docs/github/quickstart).
3. Create GitHub environments named `crates-io`, `pypi`, `npm`, `go` and `rubygems`. Restrict deployments to the intended refs. Configure approvals where available. The environments for downstream packages also need to accept release tags for manual recovery.
4. In `crates-io`, configure a short-lived `CARGO_REGISTRY_TOKEN` with permission to publish new crates and updates. After initial registration, configure [trusted publishing](https://crates.io/docs/trusted-publishing) for all published crates using `bosun-ai/graaf-lang`, `release.yml` and the `crates-io` environment. Remove the bootstrap token. The CLI then obtains a short-lived identity. The [new-crate rate limit](https://crates.io/docs/rate-limits) can interrupt the first release. The workflow retries registry throttling up to three times, waiting just over ten minutes between attempts. Other errors stop the job.
5. On PyPI, add a [pending trusted publisher](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/) for `graaf-lang`, owner `bosun-ai`, repository `graaf-lang`, workflow `release.yml`, environment `pypi`. The publishing job runs directly in that workflow. It requires no PyPI API key.
6. For npm, configure [trusted publishing](https://docs.npmjs.com/trusted-publishers/) for the same repository and workflow with environment `npm`. If the name needs an initial publish before this is possible, set a short-lived granular `NPM_TOKEN` in that environment with the required automation permissions. Remove it once trusted publishing works. The repository URL in `package.json` must match GitHub.
7. For Go, allow the workflow token to create `bindings/go/v*` tags. The module uses the [Go subdirectory version convention](https://go.dev/ref/mod#vcs-version). There is no registry secret. The [tag commit](../scripts/go-commit.sh) adds `bindings/go/graaf.wasm`, the guides in `guides/` and shared fixtures in `testdata/`. Go module archives skip symbolic links, so the script places the tracked `codegen/_api.go` contents directly in `codegen.go` for that tag. CI extracts that module and runs its tests and example outside the checkout. The script uses a temporary Git index and leaves `main` unchanged.
8. On RubyGems, set up a [trusted publisher](https://guides.rubygems.org/trusted-publishing/) for `graaf-lang`, `bosun-ai/graaf-lang`, `release.yml` and the `rubygems` environment. For a pending publisher, set `RUBYGEMS_OWNER_ID` in that environment to the numeric RubyGems owner ID. The job obtains short-lived credentials and pushes the gem that passed CI.
9. After configuration and explicit approval, enable **Check and release Graaf** in GitHub Actions and set `GRAAF_RELEASES=true`. The next eligible push to `main` prepares a release PR. Inspect its version and changelog, wait for the checks, then merge the PR. Prefer squash merging from an up-to-date branch.

## Publish and recover

Only an associated, merged `release-plz-*` PR from the same repository can start Rust publication. `release_always = false` supplies an independent check in release-plz. The [crate job](../scripts/release-crates.sh) publishes in dependency order. A non-draft GitHub release and a tag whose files match the tested revision are required before the other jobs can run.

If a job fails, first inspect the registry and release state for that version. Re-run failed jobs from the original run to reuse its successful builds. A partially completed Rust release skips crate versions that already exist. For a missed downstream package, run **Check and release Graaf** manually on its existing `vX.Y.Z` tag and select only `python`, `typescript`, `go` or `ruby`. The workflow rebuilds and tests that revision, checks for the corresponding release and publishes only the selected distribution. The default `checks` choice never publishes.

Do not replace an existing Go tag or try to overwrite an immutable distribution. Correct the source and prepare a new version if the published contents need to change.
