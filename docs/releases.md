# Releasing Graaf

[Check and release Graaf](../.github/workflows/release.yml) distributes the five [packages](../README.md#install) from a GitHub release. To pause publication, set `GRAAF_RELEASES=false` in repository variables. Pull requests still run [CI](../.github/workflows/ci.yml).

## What starts a release?

| Event | Result |
| --- | --- |
| Ordinary push to `main` | [release-plz](https://release-plz.dev/docs/config) prepares or updates a release PR. |
| Merge of a `release-plz-*` PR from this repository into `main` | Create one GitHub release and tag, then start a separate distribution run on the tag. |
| Publish a stable GitHub release by hand | The `release.published` event starts the same distribution process. |
| Push a tag without a release, save a draft or publish a prerelease | No package uploads. |
| Manual run with `checks` (the default) | Test only. |
| Manual run with a channel selected | Rebuild and test an existing published tag, then run that channel. |

GitHub [suppresses release events from its own workflow token](https://docs.github.com/en/actions/concepts/security/github_token#when-github_token-triggers-workflow-runs). The job that creates the release uses that token and [dispatches the tag run explicitly](https://cli.github.com/manual/gh_workflow_run). It checks that the tag is in the tested commit’s history and has identical files. Only this job needs `actions: write`.

Both paths run the full suite on the tag. The [release check](../scripts/release-plan.sh) reads the release back from GitHub. All workspace versions must agree, the ref must be `vX.Y.Z` for that version, and the tag must point to the tested commit in `main`’s history. Only a published, stable release can reach the five independent package jobs.

## One version

The [workspace configuration](../release-plz.toml) uses Git tags to track changes, including changes to just one language package. Only `graaf-packages` creates the shared tag, release and changelog. Git-only mode skips crate uploads. The [registry configuration](../.github/crates.toml) publishes only the public Rust crates in dependency order. It cannot create tags or releases. The adapters and benchmarks stay off crates.io. The workspace lists `graaf-schemars` first because the published `graaf-lang` examples depend on it. Cargo resolves that versioned development dependency during packaging, while release-plz orders only build and regular dependencies.

The release PR updates `workspace.package.version`, Rust dependencies and `Cargo.lock`. Python and Ruby read the Cargo version. CI sets the npm version in its build checkout before packing. Go tags include the module directory.

| Destination | Package or tag | Contents |
| --- | --- | --- |
| crates.io | `graaf-lang` | Library imported as `graaf`, including derives |
| crates.io | `graaf-derive`, `graaf-schema`, `graaf-contracts`, `graaf-core`, `graaf-format` | The Rust dependencies of the reader |
| crates.io | `graaf-schemars`, `graaf-edit`, `graaf-analysis`, `graaf-diff`, `graaf-bindings` | Optional schema interop, editing, analysis, comparison and host registry |
| GitHub | `vX.Y.Z` | Release and shared changelog |
| PyPI | `graaf-lang` | Python source archive and CPython stable-ABI wheels |
| npm | `@bosun-ai/graaf-lang` | ESM, TypeScript declarations and WebAssembly |
| Go | `github.com/bosun-ai/graaf-lang/bindings/go` | `bindings/go/vX.Y.Z` tag with the tested WASI binary |
| RubyGems | `graaf-lang` | Ruby module, RBS signatures and the tested WASI binary |

The [npm scope](https://docs.npmjs.com/creating-and-publishing-an-organization-scoped-package/) and [Go module path](https://go.dev/ref/mod#module-path) identify Bosun. [PyPI](https://docs.pypi.org/organization-accounts/org-acc-faq/) and [RubyGems](https://guides.rubygems.org/organizations/) let organizations manage ownership. Each registry requires a unique name. Users install `graaf-lang` on either service.

The Go [module tag](https://go.dev/ref/mod#vcs-version) points to a [separate commit](../scripts/go-commit.sh) with the tested WASI binary, guides and fixtures. Go module archives skip symlinks, so the script places the `codegen/_api.go` contents in `codegen.go` for that tag. It uses a temporary Git index and leaves `main` unchanged. CI extracts the module and runs its tests and examples outside the checkout.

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

CI runs the [README programs](../README.md#find-the-shortcut) with and without a shortcut, checks authorship, links and licenses inside the archives, and tests the installed packages. The [release tests](../scripts/test-release.sh) use local Git history and sample GitHub responses. Every build installs and tests the npm tarball. Only release PRs run `npm publish --dry-run` because npm rejects an existing version even in a dry run. This lets ordinary PRs and channel retries test an already published version. Only distribution runs upload artifacts for the publishing jobs.

The wheel targets are Linux x86-64 and Arm64, macOS universal2, and Windows x86-64. The minimum stable ABI is CPython 3.10. Other compatible platforms can build from the Python source distribution with Rust installed. Free-threaded Python wheels are outside this matrix.

## First release checklist

GitHub Actions needs **no stored secrets** for these releases. The four registry jobs request short-lived credentials through OpenID Connect (OIDC). Each registry checks which repository, workflow and environment requested access. Go uses GitHub’s temporary job token to create the module tag.

### Before activation

1. Confirm package names, the [MIT license](../LICENSE) and the [GitHub environments](https://github.com/bosun-ai/graaf-lang/settings/environments). Each accepts only tags matching `v*.*.*`. Protect those tags and choose any required reviewers. The [release check](../scripts/release-plan.sh) checks the exact tag, commit, version and published release.
2. Set the repository variable `GRAAF_REGISTRATION_TAG` to the exact first tag, for example `v0.1.0`. Verify it against the release PR before merging. **Only that tag** leaves the first Rust and npm uploads to a maintainer. The run still builds and tests every package. It publishes the other three channels. Retries on this tag follow the same restriction.
3. Set up the pending publishers below. Use GitHub owner `bosun-ai`, repository `graaf-lang`, workflow filename `release.yml` and the exact environment in the table. The publishing jobs run in this workflow. The reusable `ci.yml` builds and tests the packages.

| Environment | First release | Future releases |
| --- | --- | --- |
| `pypi` | Add a [pending publisher](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/) for `graaf-lang` in your PyPI account. | The first upload makes the publisher permanent. |
| `rubygems` | Add a [pending publisher](https://guides.rubygems.org/trusted-publishing/adding-a-publisher/) for `graaf-lang`. Set the GitHub environment variable `RUBYGEMS_OWNER_ID` to the [numeric account ID](https://github.com/rubygems/configure-rubygems-credentials#trusted-publisher-recommended) on the pending publishers page. | Remove that variable once RubyGems creates the gem. Keep the publisher. |
| `go` | Allow the job token to create `bindings/go/v*` tags. | The same tag workflow publishes each version. |
| `crates-io` | Register the 11 crates from the approved tag using the steps below. | [release-plz](https://release-plz.dev/docs/github/quickstart) obtains a crates.io token for the run and skips published versions. |
| `npm` | Publish the tested `@bosun-ai/graaf-lang` archive once with an authorized npm account. | Allow direct publishing from `release.yml` with the command below. |

### Activate after owner approval

1. Allow Actions to create pull requests and write release branches. Enable [Check and release Graaf](https://github.com/bosun-ai/graaf-lang/actions/workflows/release.yml) and set `GRAAF_RELEASES=true`. The next eligible push to `main` prepares a release PR.
2. Review the version and changelog. GitHub may ask someone with write access to [approve checks on an Actions-created PR](https://docs.github.com/en/actions/concepts/security/github_token#when-github_token-triggers-workflow-runs). Wait for the checks, then squash merge the up-to-date release PR.
3. Confirm the new GitHub release and the successful distribution run on its tag. Check the PyPI, RubyGems and Go results before completing the two owner uploads.

### Register Rust and npm

**The following uploads are public.** Use a clean checkout of the approved tag. Verify that its commit matches the successful distribution run. Use the run ID for the tag, since the PR run only tests the packages.

[crates.io](https://crates.io/docs/trusted-publishing) requires each crate to exist before it can trust a workflow. Use your local Cargo credential provider with a short-lived token that can register new crates. Check the workspace first, then publish it from the root of the tagged checkout.

```sh
cargo publish --workspace --locked --dry-run
cargo publish --workspace --locked
```

If crates.io [rate limits new names](https://crates.io/docs/rate-limits), wait for the stated retry time, confirm published versions and exclude each accepted crate with `--exclude <crate>` on retry. Revoke the local token after registration. Under **Settings → Trusted Publishing**, add the GitHub publisher above to **each** public crate, with environment `crates-io`. Repeat this step whenever you add a new crate.

For [npm](https://docs.npmjs.com/creating-and-publishing-an-organization-scoped-package/), sign in with an account that can publish in `@bosun-ai` and has two-factor authentication enabled. Set `RUN_ID` to the distribution run ID. Download the [tested artifact](https://cli.github.com/manual/gh_run_download) into an empty directory, inspect it and publish it once.

```sh
test "$(gh run view "$RUN_ID" --json headSha --jq .headSha)" = "$(git rev-parse HEAD)"
gh run download "$RUN_ID" --name npm --dir dist
python3 scripts/check-archives.py dist/*.tgz
npm publish --ignore-scripts --access public ./dist/*.tgz
```

Just before the **next** release, configure [npm trust](https://docs.npmjs.com/cli/v11/commands/npm-trust/) using npm 11.15.0 or later. A [new configuration expires](https://docs.npmjs.com/trusted-publishers/#trusted-publisher-configuration-expiry) unless this workflow publishes successfully within two days. The direct publish permission lets the GitHub release finish without a second approval on npm.

```sh
npm trust github @bosun-ai/graaf-lang \
  --repository bosun-ai/graaf-lang --file release.yml \
  --environment npm --allow-publish
```

In npm package settings, require two-factor authentication and disallow publishing tokens. Keep `GRAAF_REGISTRATION_TAG` at the original tag so retries stay safe. Other tags automatically use all five jobs. Verify the first automated upload on each registry.

## Recover one channel

Inspect the release, tag and registry before retrying. Re-run failed jobs in the distribution run to reuse its tested artifacts. The [crate job](../scripts/release-crates.sh) skips versions that already exist. PyPI also accepts a partial retry. A failure on one channel leaves the others free to finish.

For a new run, select **Check and release Graaf**, choose the existing release tag and select `crates`, `python`, `typescript`, `go` or `ruby`. The CLI equivalent below retries only the Python packages. Substitute the actual published tag.

```sh
gh workflow run release.yml --ref v0.1.0 -f retry=python
```

Use `all` only if distribution never started. If the release was published while automation was disabled, enabling the workflow does not replay the event. Never move a published tag or overwrite a distribution. Prepare a new version to correct published contents.

## Before changing visibility

Review all reachable commits, branch names, tags, examples and artifacts for private data. Run `gitleaks git --log-opts=--all --redact`. Review the findings privately and rotate any exposed credentials. A clean pattern scan cannot establish that the history contains no confidential information. Check links, contributor attribution, [reporting instructions](../SECURITY.md), a working private contact channel and [compatibility](compatibility.md). Changing visibility and enabling publication are separate owner decisions. Do not use a release run to test visibility.
