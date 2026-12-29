# Releasing Graaf

**Publication is off until the owner approves the first release.** Keep [Check and release Graaf](../.github/workflows/release.yml) disabled in Actions and `GRAAF_RELEASES=false` in repository variables. Pull requests run [CI](../.github/workflows/ci.yml) and test the packages locally.

## What starts a release?

| Event after activation | Result |
| --- | --- |
| Ordinary push to `main` | [release-plz](https://release-plz.dev/docs/config) prepares or updates a release PR. |
| Merge of a `release-plz-*` PR from this repository into `main` | Create one GitHub release and tag, then start a separate distribution run on the tag. |
| Publish a stable GitHub release by hand | The `release.published` event starts the same distribution process. |
| Push a tag without a release, save a draft or publish a prerelease | No package uploads. |
| Manual run with `checks` (the default) | Test only. |
| Manual run with a channel selected | Rebuild and test an existing published tag, then run that channel. |

GitHub [suppresses release events from its own workflow token](https://docs.github.com/en/actions/concepts/security/github_token#when-github_token-triggers-workflow-runs). The job that creates the release uses that token and [dispatches the tag run explicitly](https://cli.github.com/manual/gh_workflow_run). It checks that the tag is in the tested commit’s history and has identical files. Only this job needs `actions: write`. A separate bot token, if configured, is used only for the PR.

Both paths run the full suite on the tag. The [release check](../scripts/release-plan.sh) reads the release back from GitHub. All workspace versions must agree, the ref must be `vX.Y.Z` for that version, and the tag must point to the tested commit in `main`’s history. Only a published, stable release can reach the five independent package jobs.

## One version

The [workspace configuration](../release-plz.toml) uses Git tags to track changes, including changes to just one language package. Only `graaf-packages` creates the shared tag, release and changelog. Git-only mode skips crate uploads. The [registry configuration](../.github/crates.toml) publishes only the public Rust crates in dependency order. It cannot create tags or releases. The adapters and benchmarks stay off crates.io. The workspace lists `graaf-schemars` first because the published `graaf-lang` examples depend on it. Cargo resolves that versioned development dependency during packaging, while release-plz orders only build and regular dependencies.

The release PR updates `workspace.package.version`, Rust dependencies and `Cargo.lock`. Python and Ruby read the Cargo version. CI sets the npm version in its build checkout before packing. Go tags include the module directory.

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

## Check without publishing

Run the [development checks](../AGENTS.md) and [binding tests](bindings.md). In a clean checkout with stable Cargo and Python 3.11+ run the following.

```sh
sh scripts/test-release.sh
cargo package --workspace --locked --exclude graaf-benchmarks --exclude graaf-packages
python3 scripts/check-archives.py target/package/*.crate
sh scripts/check-quickstart.sh rust
python3 -m pip install --group generate
npm ci --ignore-scripts --prefix bindings/typescript
python3 scripts/bindings/generate.py --check
cargo publish --workspace --locked --dry-run
actionlint
shellcheck scripts/*.sh
zizmor --offline .github/workflows
```

Use the workspace dry run for an unpublished version. Cargo can verify local dependencies together before their first registry upload. A single-crate dry run may fail because another crate has yet to ship.

CI runs the [README programs](../README.md#find-the-shortcut) with and without a shortcut, checks authorship, links and licenses inside the archives, and tests the installed packages. The [release tests](../scripts/test-release.sh) use local Git history and sample GitHub responses. Only distribution runs upload the Python, npm, Go and Ruby artifacts for the publishing jobs.

The wheel targets are Linux x86-64 and Arm64, macOS universal2, and Windows x86-64. The minimum stable ABI is CPython 3.10. Other compatible platforms can build from the Python source distribution with Rust installed. Free-threaded Python wheels are outside this matrix.

## First release checklist

1. Confirm ownership and availability of every name, the package contents and the decision to publish publicly. Review the [MIT license](../LICENSE).
2. Allow the release bot to create pull requests and write release branches. GitHub's built-in token needs the repository setting for creating pull requests. A narrowly scoped `RELEASE_PLZ_TOKEN` can be used for release PRs when normal PR events or branch rules need a separate bot. See the [release-plz GitHub setup](https://release-plz.dev/docs/github/quickstart).
3. Create GitHub environments named `crates-io`, `pypi`, `npm`, `go` and `rubygems`. Allow deployments only from release tags (`v*`). Protect these tags and configure reviewers as appropriate. Package jobs never run on `main`.
4. In `crates-io`, configure a short-lived `CARGO_REGISTRY_TOKEN` with permission to publish new crates and updates. After initial registration, configure [trusted publishing](https://crates.io/docs/trusted-publishing) for all published crates using `bosun-ai/graaf-lang`, `release.yml` and the `crates-io` environment. Remove the bootstrap token. The CLI then obtains a short-lived identity. The [new-crate rate limit](https://crates.io/docs/rate-limits) can interrupt the first release. The workflow retries registry throttling up to three times, waiting just over ten minutes between attempts. Other errors stop the job.
5. On PyPI, add a [pending trusted publisher](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/) for `graaf-lang`, owner `bosun-ai`, repository `graaf-lang`, workflow `release.yml`, environment `pypi`. The publishing job runs directly in that workflow. It requires no PyPI API key.
6. For npm, configure [trusted publishing](https://docs.npmjs.com/trusted-publishers/) for the same repository and workflow with environment `npm`. If the name needs an initial publish before this is possible, set a short-lived granular `NPM_TOKEN` in that environment with the required automation permissions. Remove it once trusted publishing works. Register the trusted publisher close to the first upload. [npm expires unverified configurations after two days](https://docs.npmjs.com/trusted-publishers/#trusted-publisher-configuration-expiry). The repository URL in `package.json` must match GitHub.
7. For Go, allow the workflow token to create `bindings/go/v*` tags. The module uses the [Go subdirectory version convention](https://go.dev/ref/mod#vcs-version). There is no registry secret. The [tag commit](../scripts/go-commit.sh) adds `bindings/go/graaf.wasm`, the guides in `guides/` and shared fixtures in `testdata/`. Go module archives skip symbolic links, so the script places the tracked `codegen/_api.go` contents directly in `codegen.go` for that tag. CI extracts that module and runs its tests and example outside the checkout. The script uses a temporary Git index and leaves `main` unchanged.
8. On RubyGems, set up a [trusted publisher](https://guides.rubygems.org/trusted-publishing/) for `graaf-lang`, `bosun-ai/graaf-lang`, `release.yml` and the `rubygems` environment. For a pending publisher, set `RUBYGEMS_OWNER_ID` in that environment to the numeric RubyGems owner ID. Remove that variable after the gem is registered. The job obtains short-lived credentials and pushes the gem that passed CI.
9. After configuration and explicit approval, enable **Check and release Graaf** in GitHub Actions and set `GRAAF_RELEASES=true`. The next eligible push to `main` prepares a release PR. Merging this PR will publish a GitHub release and start distribution. Inspect its version and changelog, wait for the checks, then merge the PR. Prefer squash merging from an up-to-date branch.

## Recover one channel

Inspect the release, tag and registry before retrying. Re-run failed jobs in the distribution run to reuse its tested artifacts. The [crate job](../scripts/release-crates.sh) skips versions that already exist. PyPI also accepts a partial retry. A failure on one channel leaves the others free to finish.

For a new run, select **Check and release Graaf**, choose the existing release tag and select `crates`, `python`, `typescript`, `go` or `ruby`. The CLI equivalent below retries only the Python packages. Substitute the actual published tag.

```sh
gh workflow run release.yml --ref v0.1.0 -f retry=python
```

Use `all` only if distribution never started. If the release was published while automation was disabled, enabling the workflow does not replay the event. Never move a published tag or overwrite a distribution. Prepare a new version to correct published contents.

## Before changing visibility

Review all reachable commits, branch names, tags, examples and artifacts for private data. Run `gitleaks git --log-opts=--all --redact`. Review the findings privately and rotate any exposed credentials. A clean pattern scan cannot establish that the history contains no confidential information. Check links, contributor attribution, [reporting instructions](../SECURITY.md), a working private contact channel and [compatibility](compatibility.md). Changing visibility and enabling publication are separate owner decisions. Do not use a release run to test visibility.
