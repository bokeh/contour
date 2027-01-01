# Developing Bokeh Contour

Run the commands below from the repository root. Rustup installs the version and WebAssembly target pinned in [rust-toolchain.toml](rust-toolchain.toml). The packaged library supports Rust 1.88 or later. The demos and development tools use the pinned toolchain. The [workspace](Cargo.toml) shares one `Cargo.lock` and one `target/` directory. Cargo selects the kernel by default.

| Package | Contents |
| --- | --- |
| [bokeh-contour](rust/src/lib.rs) | Native and WebAssembly library, [minimal examples](rust/examples) and [benchmarks](rust/benches) |
| [@bokeh/contour](typescript/) | TypeScript wrapper, embedded Wasm and [examples](typescript/examples) |
| [bokeh-contour for Python](python/) | NumPy API, [examples](python/examples) and private [contour-ctypes](python/native/) adapter |
| [WebAssembly interface](wasm/ABI.md) | ABI v1 contract and [direct calls](wasm/examples) |
| [contour-demo](demos/README.md) | Desktop and browser demos, graded meshes, SVG examples and rendering tests |
| [contour-demo-mesher](demos/mesher/Cargo.toml) | Private browser bridge to the native graded plate generator |
| [contour-tools](tools/Cargo.toml) | Mesh fixtures, benchmark utilities, mutation tests and optional Wasmtime host |

The kernel has no crate dependencies. Cargo resolves the workspace together, so a fresh checkout may need registry access and the pinned Git source even for a kernel command. Use `--offline` with a populated cache. The documentation examples and full checks require Node 24. The optional V8 benchmark comparison also uses Node.js.

The demos and benchmark fixtures share [mesh helpers](tools/src/lib.rs) backed by [Earthmover's triangular](https://github.com/earth-mover/triangular) with its Python bindings disabled. [tools/Cargo.toml](tools/Cargo.toml) pins a Git revision because the crates.io name belongs to another project. When updating the pin, refresh the root lockfile, the browser mesher’s [third-party notices](demos/mesher/THIRD_PARTY_LICENSES.txt) and the mesh boundary checks. Face order can change even when connectivity stays the same.

## Kernel layout

Start at `Engine::contours` in [lib.rs](rust/src/lib.rs). The Rust API, [native Python adapter](python/native/src/lib.rs) and [WebAssembly exports](rust/src/wasm.rs) all use it.

1. [mesh.rs](rust/src/mesh.rs) builds the active cells and finds crossings. Grid cells and explicit triangles share the same edge walk.
2. [trace.rs](rust/src/trace.rs) joins directed segments into lines or closed rings.
3. [polygon.rs](rust/src/polygon.rs) groups rings into exteriors and holes. The engine copies the result into the flat arrays in `Output`.

Tests that inspect private data live under each module's directory. [rust/src/tests/](rust/src/tests/) contains the shared fixtures, end-to-end cases and property tests.

The native crate forbids unsafe Rust, including the host entry points compiled for tests. On wasm32, Rust treats the fixed export names as unsafe attributes. The crate denies unsafe code with exceptions for the five exports in [wasm.rs](rust/src/wasm.rs). Keep names unique and the function bodies safe. The mesh, tracing and polygon modules forbid unsafe code on every target.

## Everyday changes

Run `cargo test --locked` for the kernel, or filter by test name with `cargo test --locked saddle`. The kernel tests need only the Rust toolchain and a linker.

For workspace checks, install Python 3.11 or newer, Node 24 with npm and [actionlint](https://github.com/rhysd/actionlint). Install [uv](https://docs.astral.sh/uv/) for the Python package, site and release rehearsal. Use `python3` in place of `python` if needed.

On Windows, use PowerShell with Git, Rustup's MSVC toolchain and the **Desktop development with C++** workload from Visual Studio Build Tools, including the Windows SDK. Use `npm.cmd` if PowerShell blocks the npm script. Git checks out text files with LF endings and preserves the binary demo data. You can run these commands directly in PowerShell without WSL.

```sh
rustup component add rustfmt clippy
npm ci --ignore-scripts --prefix typescript
python -m tools.dev check
```

The [workspace checks](tools/workspace.py) are the same ones CI runs. Add `--help` to any command below to see its options.

| Command | What it runs |
| --- | --- |
| `python -m tools.dev test` | Rust tests, native examples, freshly built WebAssembly modules and headless Contour Lab tests |
| `python -m tools.dev lint` | Rustfmt, Clippy, error table checks, actionlint and Oxlint |
| `python -m tools.dev check` | `test`, `lint` and rustdoc |
| `python -m tools.dev check --quick` | The same checks without Wasmtime, the desktop GUI or actionlint |
| `python -m tools.python test --types` | Installed wheel, examples, pytest and three type checkers |
| `python -m tools.docs` | Rust reference and offline browser demo |
| `python -m tools.rust_coverage` | Rust kernel coverage and generated case counts |
| `python -m tools.bench` | Native, Node and Wasmtime benchmarks |
| `python -m tools.rehearse` | Local rehearsal without publication |

Run `uvx pytest@9.2.0 -q tools/tests` for the [developer tool tests](tools/tests/). The [Python package tests](python/tests/) run against an installed wheel with `python -m tools.python test`.

Use `npm test --prefix typescript` for the installed TypeScript package. For the full documentation site, see [Documentation](#documentation).

Clippy checks the full native workspace and separately compiles the kernel and demo mesher for `wasm32-unknown-unknown`. Explain each unsafe block in the ctypes adapter with a nearby `SAFETY` comment that identifies what guarantees the pointer's validity and lifetime.

A small reproducer for a tracing bug should include coordinates, connectivity, sample values, thresholds, and the expected path or ring. Check adjacent bands, missing samples, exact hits and a second call with the same engine when applicable.

### Error messages

Edit the [Rust error definitions](rust/src/error/kinds.rs) to change a kernel message. Keep existing numeric codes stable across all interfaces. Regenerate the Python and TypeScript tables and commit both files with the Rust change.

```sh
cargo run --locked -p contour-tools --bin errors
```

The generator uses each Rust error's `code()` and `Display` text, capitalizing the first letter for both bindings. The CI lint job and pre-push hook run the same command with `-- --check` to catch missing or stale tables without writing files.

### Optional Git hooks

With [pre-commit](https://pre-commit.com/) 4 or newer installed, run this once per clone. Git shares the hooks across linked worktrees. Branches without the configuration skip them.

```sh
pre-commit install --install-hooks --allow-missing-config
```

The [configuration](.pre-commit-config.yaml) checks staged files for whitespace, line endings, merge conflicts and malformed JSON, TOML or YAML. It runs Ruff for Python and workspace Rustfmt when Rust files change. Review and stage any automatic whitespace fixes before retrying the commit.

Before a push, the hooks run `python -m tools.dev lint` and the developer tooling tests. Install the development tools above. Pre-commit installs pytest in an isolated environment. Run either stage manually from the repository root.

```sh
pre-commit run --all-files --hook-stage pre-commit
pre-commit run --all-files --hook-stage pre-push
```

To remove both hooks, run `pre-commit uninstall --hook-type pre-commit --hook-type pre-push`. CI runs the checks independently of your local installation.

### TypeScript

With Node 24 and npm, run `npm ci --ignore-scripts`, `npm run lint` and `npm test` from [typescript/](typescript/). The tests build the release module, install the tarball offline in a temporary project and check the public declarations and JavaScript API there. Use `npm pack` to create a local tarball for another project. Keep its version and lockfile in sync with the kernel version.

The library, consumer tests, executable snippets and site share [strict compiler settings](typescript/tsconfig.strict.json), including checked indexed access and exact optional properties. Validate caller-supplied values before indexing. [Oxlint](.oxlintrc.json) checks correctness, suspicious code and performance.

Add accepted and rejected calls to the [TypeScript consumer test](typescript/test/public.ts). Put `@ts-expect-error` directly above each rejected call and explain why it should fail. The compiler reports an unused directive if the call becomes valid.

### Python

Install `uv` and a platform linker. The [wheel check](tools/python.py) builds the source archive and a wheel from it, installs the wheel in a temporary environment and runs the [examples](python/examples/) and [tests](python/tests/). It checks the package versions, license copies and archive contents.

```sh
python -m tools.python test --types
python -m tools.python test --version 3.14t
uvx ruff@0.17.8 format --check python benchmarks tools
uvx ruff@0.17.8 check python benchmarks tools
```

Adding `--types` runs [mypy, Pyright and ty](tools/python.py) on the implementation and then on the examples and [wheel consumer](python/typing/consumer.py) separately. Mypy and [Pyright](python/pyproject.toml) use strict mode. Pyright also checks the installed package for incomplete public types. Warnings fail the ty check. Run `python -m tools.python types` to check types on a freshly installed wheel without running the test suite. In CI, look under **Python types** for a separate step and log for each checker. [Ruff](.ruff.toml) targets Python 3.11 across the package, benchmarks and release tools.

Add valid calls and `assert_type` checks to the wheel consumer, which also runs as a Python script. Put [rejected calls](python/typing/rejected.py) on separate lines with the expected error codes. If a checker starts accepting a call, the unused ignore fails its CI step. Keep shape and value checks in [pytest](python/tests/).

The [private adapter](python/native/src/lib.rs) is a separate Cargo package. Only its C interface converts raw pointers into slices. Each native worker gets an `Engine::fork` of the first engine, shares its immutable topology and borrows a common NumPy sample buffer. With `copy_inputs=True`, Python prepares private sample and threshold arrays before dividing the levels among workers. Keep inputs alive and unchanged until all workers return. Copy output before reusing the worker.

The [Python bindings](python/src/bokeh_contour/native.py) check `contour_abi_version()` when loading the shared library. Keep that query stable. If a signature, buffer layout or ownership rule changes incompatibly, bump the private ABI version in both files and update the Rust contract test and [wheel tests](python/tests/test_native_abi.py). The package version and the standalone WebAssembly ABI are independent of this number.

For [parity checks](benchmarks/parity.py), build the standalone WebAssembly module first. The script installs Wasmtime in the temporary environment after the native tests. The [development host](benchmarks/wasm_host.py) runs a private instance per worker. The tests compare all seven native and WebAssembly output arrays byte for byte at matching worker counts (one, two and four). Across worker counts, closed paths may start at different vertices.

```sh
cargo build --locked --release --target wasm32-unknown-unknown
python -m tools.python test --parity
```

Keep the version in `rust/Cargo.toml`, `typescript/package.json` and its lockfile, `python/pyproject.toml` and `python/native/Cargo.toml` in sync. The Rust and Python distributions each include a copy of the root license.

### Building Python wheels

```sh
uv build python --out-dir target/python/dist
```

The source archive contains a [minimal workspace](python/sdist.toml) with the two local crates. The [Hatchling hook](python/hatch_build.py) compiles the native library when building the wheel. Building a wheel from the archive needs a Rust compiler and linker. Cargo builds offline without the demo or tool dependencies. Use `uv build python --wheel` for a direct build from the checkout.

Each wheel includes the compiled contour library and uses the `py3-none` Python and ABI tags. The adapter links to neither CPython nor the NumPy C API. A direct Linux build produces a host-specific wheel. The [wheel workflow](.github/workflows/wheels.yml) uses [cibuildwheel](python/pyproject.toml) to build and test on x86-64 and ARM64 for macOS, Windows, manylinux 2.28 and musllinux 1.2. Linux runs both container builds per CPU.

The wheel workflow runs alongside CI on pull requests and pushes to `main` that change `python/`, `rust/`, the workspace manifest or lockfile, the Rust toolchain pin or the workflow itself. Version tags and manual runs always build all nine wheels, including Pyodide. GitHub Actions keeps the artifacts for 14 days. The workflow does not upload to a package registry.

#### Pyodide

Build from the same source archive on Linux or macOS. Run these commands from the repository root after `uv build python --out-dir target/python/dist`.

```sh
rustup target add wasm32-unknown-emscripten
RUSTUP_TOOLCHAIN=1.99.0 uvx cibuildwheel@4.4.0 --only cp314-pyodide_wasm32 \
  --output-dir target/python/dist target/python/dist/bokeh_contour-*.tar.gz
```

The wheel packages the ctypes adapter as a shared library for [Pyodide 314](https://pyodide.org/en/stable/development/abi/314.html). It has a different target and memory model from the standalone `contour.wasm`. Update the Pyodide version, Emscripten version check and wheel platform tag together. The wheel tests run inside Pyodide with Node. They exercise the single-worker API and check that both constructors reject extra workers.

### Documentation

Write API documentation in Rust doc comments. The crate overview in [src/lib.rs](rust/src/lib.rs) includes [rust/docs/API.md](rust/docs/API.md). Use `cargo doc --locked --no-deps --open` to preview the standard reference and `cargo test --locked --doc` to run the examples in the guide and README.

Run `python -m tools.docs` to build the Rust reference and a separate [browser demo](demos/README.md#browser-demo). Open `target/interactive/doc/contour/wasm.html` to check both fields, the mesh overlay and the lines toggle. The page embeds the contour kernel, a separate demo-only mesher and its license notices so it also works offline. The mesher uses `target/mesher/` to keep its dependency features and output separate from the shipped kernel. The reference is generated by rustdoc, using the guide's shared palette and a header linking back to the guide. Its styling and navigation live in `site/rustdoc/`.

The Starlight guide lives in [site/](site/). Building it requires the pinned Rust toolchain, Node 24, npm and `uv`. From `site/`, run `npm ci --ignore-scripts` once, then `npm run dev` while writing. Use `npm run build` and `npm run preview` to check the static site and its search index locally.

The static build writes `index.md` alongside each guide page and lists them in `dist/llms.txt` using the [sidebar](site/guide.mjs). Rustdoc stays in HTML. The [Markdown renderer](site/markdown.mjs) reads the rendered guide so every language tab includes its executable examples. Use `data-html-only` for browser instructions and `data-markdown-link="Link text"` on an interactive figure with an `id` to link back to it. Example links use a release tag at the checked-out commit or the commit itself. Source archives without Git metadata link to `main`.

Run `npm test` for the HTML and Markdown tests. The full build prepares the Rust and TypeScript outputs, runs `npm run check` on Astro components and site TypeScript, then builds the pages. It also checks links, index coverage and each Markdown code block against the corresponding HTML copy button.

Edit Markdown and MDX in `site/src/content/docs/`. The [site preparation step](tools/docs.py) generates pages from [ABI.md](wasm/ABI.md), [typescript/README.md](typescript/README.md) and the [release notes](releases/). It also builds the reference and browser demo and copies them and the gallery screenshots into `site/public/`. Restart the dev server after changing these inputs.

The site builds [the TypeScript package](typescript/) with its own pinned compiler and the same Wasm module as the browser demo. The [island map](typescript/examples/islands.ts) calls `@bokeh/contour` at build time for the guide preview and in the browser when the slider moves. The [mesh diagrams](site/src/components/MeshDiagram.astro) compute their crossings at build time. Run `npm test` in `typescript/` to check the island example against the installed package.

The [TypeScript API reference](site/src/content/docs/typescript-api.mdx) uses declarations generated from [the package source](typescript/src/index.ts) by the site's TypeScript compiler. Use `signature()` to include types and methods. The site build checks that the reference covers them all.

Keep each reader path in its owning source. The Rust tutorial displays the programs in [rust/examples/](rust/examples), including the small [Quickstart programs](site/src/content/docs/quickstart.mdx) and the saddle comparison. The raw-Wasm tutorial displays [wasm/examples/wasm.mjs](wasm/examples/wasm.mjs) and its [browser loader](wasm/examples/wasm-browser.mjs). `python -m tools.dev check` executes all five native examples, checks the standalone and opt-out Wasm exports, and runs [the raw-Wasm assertions](wasm/examples/check-wasm.mjs) and [demo mesher checks](demos/mesher/check.mjs). Rustdoc runs the README and native reference snippets. The TypeScript package tests compile and execute its README snippets and the shared Quickstart and recipe programs. The home page, Quickstart and API recipes extract named regions from these executable sources. The Python guide also reads the executable [grid example](python/examples/waves.py). Update the [Python reference](site/src/content/docs/python-api.mdx) when changing its public API. Keep inputs and expected geometry aligned across languages. Guide pages explain mesh choice and geometry. Contributor commands stay here, and protocol details stay in `wasm/ABI.md`.

## Check the binary interface

For a focused Wasmtime run, rebuild the module first. The tests load the binary directly from the default target directory.

```sh
cargo build --locked --release --target wasm32-unknown-unknown --target-dir target
cargo test --locked --release -p contour-tools --features wasmtime --lib
```

The [Wasmtime tests](tools/src/host/tests.rs) check the exported signatures, independent instances, memory growth, masks, descriptors and recovery after errors. When changing the [ABI](wasm/ABI.md), review the TypeScript adapter, the [Python development host](benchmarks/wasm_host.py) and the direct examples. Increment the ABI version for incompatible changes.

## Prepare a release candidate

Start with a clean checkout, the [development tools](#everyday-changes), Python 3.11 or newer, uv, a native linker and Node 24. The rehearsal builds the packages and documentation locally. It never publishes or creates a tag. To run just the release validation tests, use `uvx pytest@9.2.0 -q tools`.

```sh
npm ci --ignore-scripts --prefix typescript
npm ci --ignore-scripts --prefix site
python -m tools.rehearse
```

The [release script](tools/rehearse.py) runs the workspace checks, tests consumers of the packed npm and Python packages, checks Python types and WebAssembly parity, builds the site and verifies the embedded npm module byte for byte. It writes the Rust crate, npm tarball, Python source archive, host wheel and checksums to a fresh `target/rehearsal-*/` directory.

[Bundle staging](tools/bundle.mjs) checks the source revision, ABI and tag version. The five files under `target/bundle/` are `contour.wasm`, its provenance in `contour.wasm.json`, `ABI.md`, `LICENSE.txt` and `SHA256SUMS`. Verify an extracted bundle with `shasum -a 256 -c SHA256SUMS`.

To update Bokeh, copy `contour.wasm` and `contour.wasm.json` together, rebuild BokehJS and test both hosts. Bokeh's ordinary build consumes the prebuilt module.

## Continuous integration

The [CI workflow](.github/workflows/ci.yml) runs on pull requests, pushes to `main` and manual requests. The [Release workflow](.github/workflows/release.yml) calls CI and asks it to save the Rust crate and npm package as build artifacts. Rust, Python, Contour Lab and lint start alongside the WebAssembly build.

`main` requires the `CI passed` check. When you add a job to CI, include its ID in the `needs` list for `passed`. Matrix entries are covered automatically. The separate [Python wheels workflow](.github/workflows/wheels.yml) runs only for relevant changes on pull requests, so it stays outside this check.

| Suite | Versions and platforms |
| --- | --- |
| Native kernel and private ctypes ABI | Latest stable Rust on Linux, macOS and Windows |
| Packaged kernel | Rust 1.88 on Linux, with and without default features |
| WebAssembly | Node 24 on Linux and Windows, plus Wasmtime and parity with the Python 3.14 wheel on Linux |
| Contour Lab desktop | Headless tests with the pinned Rust toolchain on Linux |
| TypeScript API | Installed npm package on Node 22, 24 and 26 on Linux and Node 24 on Windows |
| Python API | Installed wheel on CPython 3.11 through 3.15 and free-threaded 3.15 on Linux, plus 3.14 on Windows |
| Python types | mypy, Pyright and ty on CPython 3.14 on Linux and Windows |
| Developer tools | Full workspace checks on Linux, quick checks on Windows, pytest and the full documentation build on both |

Run `python -m tools.dev test --no-desktop` to reproduce the WebAssembly suite or use the [desktop test command](#examples-and-demos) for Contour Lab. Without arguments, `python -m tools.dev test` runs both. Linux caches compiled Rust dependencies for WebAssembly, Contour Lab, lint and documentation. The Windows workspace job also caches Rust dependencies. Only `main` updates those caches.

The Windows workspace job runs `python -m tools.dev check --quick` in PowerShell. It passes `--no-default-features` to native workspace tests and Clippy to avoid compiling Wasmtime and the desktop GUI. It still checks both Wasm configurations, the examples, generated error tables, formatting, JavaScript lint and rustdoc.

The TypeScript tests check that the installed package embeds the Wasm module built on the same runner. On Linux, the WebAssembly, TypeScript and documentation jobs also compare their rebuilt modules with the shared artifact used for the release bundle. Linux CI measures [coverage](#coverage-and-fault-injection) for the Rust kernel, the Python API, the Rust ctypes adapter and the TypeScript API.

## GitHub Pages

CI builds and checks the documentation without deploying it. For a development or prerelease preview, download the `docs-<commit>` artifact from the Actions run within 14 days. Extract the ZIP and run `python -m http.server 8000 --bind 127.0.0.1` in the directory containing `index.html`. Open [the local preview](http://127.0.0.1:8000/).

Pushing a new stable tag starts [Release](.github/workflows/release.yml). Its final job, **Deploy docs**, publishes the site to [contour.bokeh.org](https://contour.bokeh.org/) after the packages and GitHub release are published.

If deployment fails, rerun **Deploy docs** on the original release run. It checks that the tag still identifies the latest stable release and verifies the attached documentation ZIP against the checksum from the build. Each attempt gets a unique Pages artifact. The job waits for the uploaded ID to appear in the run's artifact list, so retries can leave previous uploads in place.

To restore the site after the original run expires, dispatch [Pages](.github/workflows/pages.yml) on the latest stable tag. For example, if the latest release is 0.1.1, run

```sh
gh workflow run pages.yml --repo bokeh/contour --ref v0.1.1
```

Recovery requires an immutable release whose tag includes the workflow. It checks the ZIP against the digest GitHub recorded for that asset. It runs no build or package jobs and needs no Actions artifacts from the original release. The 0.1.0 tag predates this workflow.

Select **GitHub Actions** as the Pages source in the repository settings. Apply the [version tag rule](#one-time-setup) to the `github-pages` environment.

The guide runs at the domain root. [site/guide.mjs](site/guide.mjs) supplies the site URL to Astro and the Markdown builder. Verify domain ownership and save `contour.bokeh.org` as the custom domain in Pages before publishing the DNS record. Once the certificate is ready, enable **Enforce HTTPS** and check the guide, Rust API, browser demos and `llms.txt`.

## Issues and release notes

Choose **Bug**, **Feature**, **Task** or **Discussion** when opening an issue. Use a milestone for the target version. Apply [labels](https://github.com/bokeh/contour/labels) to the issue and link the PR with a closing reference such as `Fixes #123`.

| Label | When to use it |
| --- | --- |
| `area: kernel` | A change to contouring shared by all interfaces |
| `area: rust`, `area: typescript`, `area: python`, `area: wasm` | A change specific to one or more interfaces |
| `area: docs`, `area: demos`, `area: infrastructure` | Guides, examples, builds or release tools |
| `topic: grids`, `topic: triangles`, `topic: topology`, `topic: numerics` | Geometry or numerical behavior |
| `topic: performance`, `topic: memory`, `topic: compatibility` | Speed, storage or compatibility |
| `BREAKING`, `REGRESSION`, `BLOCKER`, `NEEDS MORE INFO` | Migration needed, previously working behavior, a release blocker or missing details |

### Draft the notes

From a checkout with full history and tags, use Python 3.11 or later and an authenticated GitHub CLI to generate suggestions for review.

```sh
python -m tools.draft_notes
```

The [draft command](tools/draft_notes.py) follows first-parent history since the highest reachable stable version tag. It looks up merged PRs and the issues they close. Changes without linked issues use the commit or PR title and the paths touched. Pass `--offline` to use only local commits and paths. Before the first tag, the draft covers the entire history.

Changes labeled `topic: performance` or `topic: memory` appear under **Performance improvements**. The `BREAKING` label takes precedence, followed by bugs and regressions. The draft omits changes classified solely as infrastructure. Use `--include-infrastructure` to review them too.

The command writes Markdown to standard output. It skips changes already linked by PR URL or full commit URL in the notes. Review the suggestions, combine related changes and omit internal housekeeping. Explain what users can do differently, and include a migration example for a breaking change. Keep the source links so a second pass shows what's left. You can collect edits in `releases/unreleased.md` between releases. The site ignores that file.

### Prepare the versioned notes

From the repository root, run the [version helper](tools/bump_version.py) with the new stable version and an opening paragraph.

```sh
python -m tools.bump_version 0.1.1 --summary "The package guides now link to two interactive examples."
```

This updates the kernel, Python adapter, Python package, npm package, both lockfiles and the README dependency example. It creates an `Unreleased` note. If you already wrote `releases/0.1.1.md`, omit `--summary` to preserve it. Review the diff and add any curated changes from the draft. The command leaves Git history and tags alone.

Keep one Markdown file per stable version in [releases/](releases/). Follow the [0.1.0 example](releases/0.1.0.md). Start with `# Bokeh Contour X.Y.Z`, then a separate paragraph containing `Unreleased` or the release date in `YYYY-MM-DD` format. Write one short summary paragraph before the details. Use absolute links to the guide so the note also works on GitHub.

The site uses the summary in [Release history](https://contour.bokeh.org/releases/) and renders the complete note on its own page. HTML and Markdown copies come from the same file. A stable GitHub release reads that file at the tagged commit. Only release candidates use GitHub's generated notes.

## GitHub releases

### One-time setup

Create the `release` and `github-pages` environments. In each, choose **Selected branches and tags**, add a single **Tag** rule for `v[0-9]*.[0-9]*.[0-9]*` and leave the branch list empty. The [Release workflow](.github/workflows/release.yml) filters tag pushes more strictly. It accepts only `vMAJOR.MINOR.PATCH` and `vMAJOR.MINOR.PATCH-rc.N` with numeric components.

Set `bokeh/release-manager` as the sole required reviewer for `release`. The team needs Read access to the repository. The workflow checks the ref and reviewer list before requesting approval and again before uploading. Both jobs use [Actions read access](https://docs.github.com/en/rest/deployments/environments#get-an-environment) to inspect the environment.

Have a repository administrator enable [immutable releases](https://docs.github.com/en/rest/repos/repos#enable-immutable-releases) before the next tag. Run the first command once and use the second to verify that it prints `true`.

```sh
gh api --method PUT repos/bokeh/contour/immutable-releases
gh api repos/bokeh/contour/immutable-releases --jq .enabled
```

[GitHub CLI](https://cli.github.com/manual/gh_release_create#immutable-releases) uploads the ZIPs to a draft before publishing. GitHub then locks the tag and assets. The workflow checks the published release and warns if protection is missing. Enabling this setting leaves existing releases such as 0.1.0 unchanged.

Configure each registry to trust GitHub Actions in `bokeh/contour`, workflow filename `release.yml`, environment `release`. The publish job exchanges its GitHub identity for short-lived credentials. It needs no stored registry tokens.

- **[crates.io](https://crates.io/docs/trusted-publishing/)** — Configure the GitHub publisher for `bokeh-contour`. Enable trusted publishing only.
- **[npm](https://docs.npmjs.com/trusted-publishers/)** — Add the publisher to `@bokeh/contour` shortly before the next release. Enable direct `npm publish` and leave dist-tag management off. A new configuration expires if it has no successful publish within two days. Use GitHub-hosted runners and npm 11.5.1 or later. Require two-factor authentication and disallow traditional tokens.
- **[PyPI](https://docs.pypi.org/trusted-publishers/)** — The pending publisher became permanent when 0.1.0 shipped. Keep it bound to the same workflow and environment.

### Rehearse and publish

1. [Prepare the version and notes](#prepare-the-versioned-notes). Replace `Unreleased` with the release date before tagging. Commit the changes and run the [local rehearsal](#prepare-a-release-candidate).
2. Run [Release](.github/workflows/release.yml) manually on the candidate branch for a hosted rehearsal. It checks the branch commit, resolves the latest stable tag and verifies the approval gate. It runs the shared checks, builds all nine wheels, checks the 12 distributions and runs the three registry clients in dry-run mode. The rehearsal stops before approval, publication and deployment. It cannot exercise registry authentication. Artifacts expire after 14 days.
3. Check **Package sizes** in the rehearsal summary. If the table changed, [apply the README patch](#update-package-sizes) in the release preparation PR and rehearse the updated commit. The docs build reads this same table.
4. To publish, push a new stable tag such as `v0.1.1` on the reviewed commit. Check the tag, commit, distribution checksums and workflow results before approving the environment. A release candidate tag such as `v0.2.0-rc.1` publishes only a GitHub prerelease with the WebAssembly ZIP.
5. The registry job verifies the tag, reviewer list, artifact manifest and any existing uploads. It compares Cargo's rebuilt crate with the tested archive before publishing. It uploads the tested npm tarball and Python files directly. The GitHub release uses the notes from the tag and includes the verified `bokeh-contour-0.1.1-wasm.zip` and `bokeh-contour-0.1.1-docs.zip`. The final job [deploys the documentation](#github-pages).
6. **Verify public packages** runs independently of the GitHub release. It checks registry metadata, the npm install index and every public download against the approved files. It retries missing files and transient network errors up to 20 times at 30-second intervals. A checksum mismatch fails immediately. Install each package in a fresh project and check the live documentation.

If publication stops partway through, rerun the failed jobs on the same run to reuse the approved files. The [distribution checks](tools/distributions.py) skip identical uploads and stop on conflicting bytes. Investigate a mismatch before proceeding. Never move a published tag or replace a published version.

Follow [Cargo's compatibility rules](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#default-requirements). For the current 0.1 series, use 0.1.1 for a compatible fix and 0.2.0 for a breaking API change. Track binary compatibility separately with `abi_version()`. Record the date in the release notes.

### Update package sizes

The hosted rehearsal measures the crate, npm archive, all native wheels, the Pyodide wheel and the standalone Wasm module. It rounds to the nearest KiB and uses gzip level 9 for the compressed module. A local build has only one host wheel, so it leaves the table alone.

On the release preparation branch, set `run` to the rehearsal run ID and download the patch for that attempt.

```sh
attempt=$(gh run view "$run" --json attempt --jq .attempt)
dir="work/sizes-$run-$attempt"
gh run download "$run" --name "package-sizes-$attempt" --dir "$dir"
git apply --check "$dir/package-sizes.patch"
git apply "$dir/package-sizes.patch"
git diff -- README.md
```

Commit the change with the release preparation PR. A matching rehearsal produces no patch. A stable tag build checks the version and rounded sizes again before requesting publication approval.

### Refresh package badges

After all public downloads match, **Verify public packages** checks the three package badges in the GitHub README. It [refreshes a cached image](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-anonymized-urls#removing-an-image-from-camos-cache) only when GitHub shows a stale copy and Shields already shows the released version. A badge warning leaves publication and deployment unaffected. If Shields is still behind, rerun **Verify public packages** on its own after the source badges catch up.

## Examples and demos

The [grid](rust/examples/grid.rs) and [triangle](rust/examples/triangles.rs) examples use the kernel directly. [Contour Lab](demos/README.md) shares its [Plotters drawing code](demos/src/plot.rs) with the [SVG examples](demos/examples). The [desktop app](demos/src/main.rs) uses egui for controls and subpixel strokes. The [terrain extracts](demos/data/README.md) are embedded in the executable.

```sh
cargo test --locked --release --all-features -p contour-demo
cargo run --locked --release -p contour-demo -- --waves
```

The tests simulate pointer input and display scaling in memory. Only launching the app requires a window system. Use `--no-default-features` with the [SVG commands](demos/README.md#svg-examples) to skip compiling the desktop backend.

## Coverage and fault injection

```sh
rustup component add llvm-tools-preview
python -m tools.rust_coverage
python -m tools.python test --coverage
python -m tools.ctypes_coverage
cargo run --locked --release -p contour-tools --bin mutations
```

The [coverage command](tools/rust_coverage.py) prints each named test once and reports how many inputs the generated tests checked. Each sweep counts a field or topology configuration once, regardless of the number of bands or assertions. Use `cargo test --locked --lib -- --show-output` to see individual sweep counts without LLVM tools. Open `target/coverage/index.html` for native kernel function, region and line coverage. It also writes `target/coverage/lcov.info` and a text summary. Test helpers and the Rust sysroot are excluded.

The Python 3.14 job runs pytest under coverage.py against the installed wheel. The `--coverage` option installs coverage.py in the temporary test environment and maps the measured files back to `python/src/bokeh_contour/`. Open `target/coverage/python/html/index.html` to inspect uncovered lines. The `coverage-python` artifact also includes `summary.md`, `lcov.info` and the Python sources.

For the Rust ctypes adapter, the same job uses uv to build a separate instrumented wheel. The script runs the Python tests against that wheel and the Rust unit tests against a separate test binary. It combines hits by source line, counting only lines in `python/native/src/lib.rs` that the wheel reports. This excludes the test code and keeps the kernel count separate. See `target/coverage/ctypes/summary.md` and `lcov.info`. Release wheels use the ordinary build.

For TypeScript coverage, run `npm run coverage` from `typescript/`. This runs the same checks as `npm test`, including the README, Quickstart and recipe programs. Coverage is collected during the runtime API tests and mapped back to `src/index.ts` through the package’s source maps. Read `target/coverage/typescript/summary.md` and `lcov.info`. The report includes a source copy with stable paths.

GitHub job summaries show the counts, and separate coverage artifacts keep the reports for 14 days. Coverage currently reports results without enforcing percentage thresholds. The WebAssembly job tests the ordinary release module.

The [README badge](https://github.com/bokeh/contour/tree/coverage) links to the breakdown by component and the CI run behind it. Each source line with an LCOV `DA` record counts once across the four reports. The combined percentage divides covered lines by measured lines. Some tools include additional lines in their summary totals.

After CI succeeds on the current tip of `main`, the [badge workflow](.github/workflows/coverage.yml) updates only `coverage.svg` and `README.md` on the separate `coverage` branch. Pull requests, release runs and incomplete reports leave the previous badge in place.

The mutation runner compiles isolated copies under `target/mutations`. Each introduced fault must fail its named test. Compiler errors and timeouts count as failures of the runner.

## Benchmarks

For Python comparisons with ContourPy and Matplotlib, see [benchmarks/](benchmarks/README.md). Run the kernel comparison with Rust and Node.js, or add `--native` to skip both WebAssembly hosts.

```sh
python -m tools.bench
```

The [benchmark script](tools/bench.py) prepares identical inputs, runs each host separately, verifies the counts and runs the topology cases. It rebuilds the WebAssembly module for the full comparison. Read the summaries in `target/medians.csv` and `target/topology.csv`. The raw samples for each selected host are in `target/native.csv`, `target/wasmtime.csv` and `target/node.csv`.

Once the inputs exist, use `cargo bench --locked --bench phase` to profile native extraction alone. Run `cargo bench --locked --bench topology` for just the topology cases.

The [fixture generator](tools/src/bin/prepare.rs) writes four grids and four irregular meshes, each with a circular bore. It uses seed 42. For comparisons across machines, copy the entire `target/data` directory so the hosts read identical little-endian files.

Each input has nine levels and 16 phases. The first four phases warm up the engine. The next 12 measure lines, bands and both in rotating order. The reporter checks point counts across hosts and layers before printing median milliseconds. Counts alone cannot verify ring topology.

Timing includes extracting packed geometry on a reused mesh. Rust borrows the samples and the WebAssembly hosts copy them into linear memory. It excludes setup, compilation, field evaluation, file access, conversion to host objects and rendering. Node measures V8 without a browser UI.

The [topology benchmark](rust/benches/topology.rs) checks geometry counts and reports the median of seven runs. Fan cases include mesh construction and input cloning. The `grid_fresh` and `grid_reused` cases extract the same straight line on a 1,024 × 1,024 grid with a new or a warmed-up engine. Other cases measure extraction after warm-up on a fixed mesh and fixed mask. The count column is the fan size, polygon count or grid sample count according to the case. It varies the index of a high-degree hub and tests many polygons with one hole each. It also compares lines and fills on seeded noise and varies missing samples and level counts on a smooth grid.

The standard mesh sizes are 125 × 88 (11,000 samples), 275 × 193 (53,075), 610 × 427 (260,470) and 860 × 602 (517,720). Each has a similarly dense triangular mesh. The Node benchmark calls the raw ABI and excludes the TypeScript package’s validation and result copies. The browser demo times one kernel call and is sensitive to browser timer resolution.
