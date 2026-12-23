# Contributing to Aesop Fenestra

Please read this before opening a pull request. For coding rules, the Android
reference workflow, testing, and validation, read [AGENTS.md](AGENTS.md) and
[docs/architecture.md](docs/architecture.md).

## Pull request rules

- **One specific thing per PR.** Strictly submit PRs that do one clear,
  focused thing. A PR that does ten things at once will most likely not be
  accepted unless we have discussed it beforehand.
- **No PRs larger than 1,000 LOC without prior discussion.** Do not open a PR
  over 1,000 lines of code without discussing it first on a GitHub issue.
- **Discuss anything beyond basic primitives first.** If you are adding a new
  library/dependency, introducing a new subsystem, or doing anything beyond
  implementing a basic Android primitive, discuss it on a GitHub issue
  before building it. Even if the feature is needed, the approach or
  library may not align with what Aesop Fenestra is trying to do or how this
  codebase is structured.

## How to approach a problem

1. Run an APK until it hits missing or broken behavior and identify the exact
   Android primitive involved.
2. Check how Android actually implements it in source rather than guessing.
3. Implement generic Android behavior so unrelated apps benefit too — no
   APK-specific hacks or fake stubs.
4. Keep changes small, focused, and tested.

See [AGENTS.md](AGENTS.md) for the full operating manual before writing code.

## AI-assisted contributions

If you use AI tools to write code for a PR:

- **Do not submit any PR larger than 1,000 LOC without discussing it first on
  a GitHub issue.**
- **Strictly keep the PR to one specific thing.** Do not submit sprawling
  multi-feature or multi-refactor PRs unless we have discussed it beforehand.
- Have your agent read [AGENTS.md](AGENTS.md) and
  [docs/architecture.md](docs/architecture.md) first, and review and verify
  every change yourself before opening the PR.
