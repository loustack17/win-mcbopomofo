# Development language

- Use English for new general-purpose identifiers, code comments, configuration labels, and development tooling.
- Keep developer instruction files, including AGENTS.md, entirely in English; do not mix languages within them.
- Write Git commit subjects and bodies entirely in English. Use English names for development branches and tooling metadata, and semantic versions for release names and tags.
- Documentation may use Traditional Chinese or English, including the root README.
- Preserve language-specific content required by the input method: Bopomofo symbols and identifiers, Chinese UI strings, dictionaries, linguistic mappings, and corresponding test data.
- Do not enforce blanket ASCII conversion or escape existing text solely to remove non-English characters. Preserve third-party content and attribution.
- Avoid invisible or bidirectional control characters in maintained source and filenames; preserve punctuation required by syntax or input-method behavior.

# Architecture direction

- Follow `docs/maintenance-direction.md` when planning cleanup or refactoring.
- Rust is the target language. Migrate the maintained C++ code incrementally until the project is native Rust; do not introduce a third implementation language.
- Write new self-contained components in Rust under `rust/`. Keep fixes to existing C++ modules in C++ until that module is migrated.
- Migrate one module at a time, remove the replaced C++ code in the same change, and never maintain two implementations.
- Treat the existing C++ tests as the behavior contract. Keep the expectations of tests whose C++ interface remains. When the tested interface is removed, port its tests to Rust with the original expected values, and drop only cases for functionality removed on purpose.
- Link a single Rust static library into each C++ executable. Confine `unsafe` to the FFI and Windows API boundaries and document every use.
- Gradually reduce maintained C, VBScript, and PowerShell code by consolidating responsibilities and removing verified dead code. Preserve required Windows build and installer integration until a validated replacement exists.
- Do not rewrite third-party dependencies or alter language statistics just to change GitHub's language chart.
- When migrating, preserve behavior but redesign for Rust instead of translating line by line.
- Follow the Rust API Guidelines (https://rust-lang.github.io/api-guidelines/) and the Pragmatic Rust Guidelines (https://microsoft.github.io/rust-guidelines/).
- Remove functionality that nothing calls instead of porting it.
- Keep modules private so that the compiler reports dead code.
- Inject clocks and other environment inputs into logic.
- Update the Rust version in `rust/rust-toolchain.toml` deliberately, together with the changes its new lints require.
- Migrate incrementally, preserve input behavior and installation compatibility, and verify each replacement before removing the old path.
- Review upstream changes against existing fork behavior, reuse current implementations and test targets, and preserve merge ancestry to avoid reapplying the same changes.

# Code style

- Name things for their intent in the words of the domain: reading, syllable, phrase, candidate, tone.
- Give each function one job at one level of abstraction.
- Comment only reasons and constraints that the code cannot express; state a shared FFI contract once. Prefer renaming or extracting to commenting.

# Release versioning

- Use Conventional Commit subjects for new changes, with English subjects and bodies.

- Use `master` as this fork's development and release trunk. Preserve `main` as the upstream reference.
- Work on a new branch and merge into `rust` or `master` only through a pull request, after both automated reviewers have finished and their valid findings are resolved. Do not push to these branches directly.
- This repository has fewer than 10 stars, so trigger CodeRabbit by hand with a pull request comment once the branch is ready, not after every push: one review per hour is included. List a path filter for each changed language that has review instructions in the CodeRabbit settings (`**/*.rs`, `**/*.go`, `**/*.py`, `**/*.tf`); `inheritance: true` keeps the Global instructions.

  ````markdown
  @coderabbitai full review --with-config
  ```yaml
  inheritance: true
  reviews:
    path_filters:
      - "**/*.rs"
  ```
  ````
- Use `rust` as the long-lived branch for the Rust migration. Merge `master` into it regularly, but never merge it into `master` or publish a GitHub release from it without the maintainer's explicit decision. Distribute its builds only as Actions artifacts versioned `2.0.0-alpha.N`.
- Use `.github/workflows/fork-ci.yml` for fork CI and releases; keep the legacy `build.yml` workflow disabled in GitHub.
- Use the full semantic version alone for release titles, without localized suffixes. Indicate testing stages with beta or rc. Publish GitHub releases as latest, non-prerelease entries so the repository sidebar displays the version.

- Follow `docs/version-metadata.md` and use `Version.cmake` as the sole version source.
- Treat upstream `7b09eef` as the historical `1.0.0-beta.1` baseline.
- Before publishing changed binaries, increment the semantic release version and Windows revision; never reuse a published version for changed contents.
- Increment Windows revision for every release within the same major/minor, including beta, rc, stable, and patch releases.
- Keep full semantic versions in binary metadata, MSI product names, installer filenames, and Actions artifact names.
- Verify generated metadata, actual binary resources, tests, and MSI properties before reporting a versioned installer as ready.
- Preserve the installer UpgradeCode and component GUIDs.

# Build and platform invariants

- Use CMake and each component's declared C++ standard. Prefer existing Windows integration boundaries and preserve portable engine components.
- Support Windows 10 and later on x86, x64, and ARM64. Validate all packaged architectures before release.
- Preserve generic executable lookup followed by architecture-specific fallback when launching packaged tools.
- Follow `docs/installer.md` for WiX extensions, license generation, upgrade UI, shutdown, and reboot behavior.
