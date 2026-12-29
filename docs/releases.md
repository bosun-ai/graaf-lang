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
| npm | `@bosun-ai/graaf-lang` | ESM, TypeScript declarations and WebAssembly |
| Go | `github.com/bosun-ai/graaf-lang/bindings/go` | `bindings/go/vX.Y.Z` tag with the tested WASI binary |
| RubyGems | `graaf-lang` | Ruby module, RBS signatures and the tested WASI binary |

The [npm scope](https://docs.npmjs.com/creating-and-publishing-an-organization-scoped-package/) and [Go module path](https://go.dev/ref/mod#module-path) identify Bosun. [PyPI](https://docs.pypi.org/organization-accounts/org-acc-faq/) and [RubyGems](https://guides.rubygems.org/organizations/) let organizations manage ownership. Each registry requires a unique name. Users install `graaf-lang` on either service.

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

Confirm package names, ownership, archive contents and the [MIT license](../LICENSE). Check the [GitHub environments](https://github.com/bosun-ai/graaf-lang/settings/environments) before adding credentials. All five are configured for **tags only** with the pattern `v*.*.*`. The [release check](../scripts/release-plan.sh) also verifies the exact version, publication state and commit. Protect the release tags and choose any required reviewers before enabling distribution.

### Connect the registries

Use owner `bosun-ai`, repository `graaf-lang` and workflow filename `release.yml` for each trusted publisher. Match the environment name exactly. Put bootstrap secrets only in their respective environments.

| Environment | Before the first upload | Once registered |
| --- | --- | --- |
| `crates-io` | Set a short-lived `CARGO_REGISTRY_TOKEN` that can register new crates and publish updates. | Set up [trusted publishing](https://crates.io/docs/trusted-publishing) for all 11 crates, then remove the token. Release-plz obtains credentials as needed. |
| `pypi` | Create a [pending publisher](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/) for `graaf-lang`. | Keep the trusted publisher. No API key is needed. |
| `npm` | For the first public upload, use a short-lived [granular `NPM_TOKEN`](https://docs.npmjs.com/about-access-tokens/) with **Read and write (publish and stage)** on the `@bosun-ai` package scope. Follow [npm’s CI requirements](https://docs.npmjs.com/using-private-packages-in-a-ci-cd-workflow/) and the organization’s two-factor policy. | Revoke the token and configure a [trusted publisher](https://docs.npmjs.com/trusted-publishers/) on `@bosun-ai/graaf-lang`. Explicitly allow `npm publish` for automatic distribution. |
| `go` | Allow the workflow token to create `bindings/go/v*` tags. | No registry secret is needed. |
| `rubygems` | Add a [pending publisher](https://guides.rubygems.org/trusted-publishing/) for `graaf-lang`. Set the environment variable `RUBYGEMS_OWNER_ID` to the numeric RubyGems account ID. | Remove that variable after the gem is registered. |

Configure the npm trusted publisher just before the first release that will use it. [Unverified publisher configurations expire after two days](https://docs.npmjs.com/trusted-publishers/#trusted-publisher-configuration-expiry). The first Rust upload may hit the [new-crate rate limit](https://crates.io/docs/rate-limits). The workflow retries throttling up to three times, waiting just over ten minutes between attempts.

The Go [module tag](https://go.dev/ref/mod#vcs-version) points to a [separate commit](../scripts/go-commit.sh) with the tested WASI binary, guides and fixtures. Go module archives skip symlinks, so the script places the `codegen/_api.go` contents in `codegen.go` for that tag. It uses a temporary Git index and leaves `main` unchanged. CI extracts the module and runs its tests and examples outside the checkout.

### Activate after owner approval

1. Confirm the release bot can create pull requests and write release branches. If branch rules or PR checks require a separate bot, configure a narrowly scoped `RELEASE_PLZ_TOKEN` for release PRs. See the [release-plz GitHub setup](https://release-plz.dev/docs/github/quickstart).
2. Enable [Check and release Graaf](https://github.com/bosun-ai/graaf-lang/actions/workflows/release.yml) and set the repository variable `GRAAF_RELEASES=true`. The next eligible push to `main` prepares a release PR.
3. Review its version and changelog, wait for the checks, then squash merge the up-to-date release PR. Merging creates the GitHub release and starts distribution.

## Recover one channel

Inspect the release, tag and registry before retrying. Re-run failed jobs in the distribution run to reuse its tested artifacts. The [crate job](../scripts/release-crates.sh) skips versions that already exist. PyPI also accepts a partial retry. A failure on one channel leaves the others free to finish.

For a new run, select **Check and release Graaf**, choose the existing release tag and select `crates`, `python`, `typescript`, `go` or `ruby`. The CLI equivalent below retries only the Python packages. Substitute the actual published tag.

```sh
gh workflow run release.yml --ref v0.1.0 -f retry=python
```

Use `all` only if distribution never started. If the release was published while automation was disabled, enabling the workflow does not replay the event. Never move a published tag or overwrite a distribution. Prepare a new version to correct published contents.

## Before changing visibility

Review all reachable commits, branch names, tags, examples and artifacts for private data. Run `gitleaks git --log-opts=--all --redact`. Review the findings privately and rotate any exposed credentials. A clean pattern scan cannot establish that the history contains no confidential information. Check links, contributor attribution, [reporting instructions](../SECURITY.md), a working private contact channel and [compatibility](compatibility.md). Changing visibility and enabling publication are separate owner decisions. Do not use a release run to test visibility.
