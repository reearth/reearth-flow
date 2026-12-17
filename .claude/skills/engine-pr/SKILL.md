---
name: engine-pr
description: Get an engine change ready for review and keep it green. Covers the engine version bump, every check engine CI runs and how to run it locally, merging main into an engine branch, and how to fill in the PR description. Use before opening or updating a PR that touches engine/, when engine CI fails, or when merging main into an engine branch.
user-invocable: true
---

# Engine PR checklist

Commands run from `engine/` unless stated. CI is defined in `.github/workflows/ci_engine.yml`; check there if anything below looks out of date.

## 1. Bump the version

Every PR that changes `engine/` must change `version` in `engine/Cargo.toml`. CI runs on the PR's merge commit and compares it with `HEAD~1`, which is main, so your version must differ from main's.

```bash
cargo set-version --bump patch
```

Commit `Cargo.toml` and `Cargo.lock` together. One bump per PR is enough unless main catches up (see section 4).

## 2. Run what CI runs

`cargo make ci` covers format, clippy, taplo, the generated-file checks and all tests. CI also runs three checks it leaves out:

```bash
cargo make ci
cargo make check-action-tracing
cargo make proj-grids-notice -- --check
cargo make check-citygml-schema      # needs xmllint
```

`check-generate-examples-cms-workflow` (part of `cargo make ci`) needs `cargo install yaml-include`. The tests take a long time; run them in the background, or run only the suite you touched (`test-rs`, `test-qc`, `test-qc-citygml-legacy`, `test-conv`, `test-conv-new-geometry`) and let CI cover the rest.

If Go or UI files changed too, run their checks as well (`server/AGENTS.md`, `ui/AGENTS.md`).

## 3. Checks that fail for non-obvious reasons

- **`check-schema` and `check-generate-examples-cms-workflow` fail on unrelated changes**, not just stale generated files. They run `git add -N .` from `engine/`, then `git diff`, so any unstaged edit to a tracked file anywhere in the repo fails them, as does any untracked file under `engine/` (which also gets marked intent-to-add). Commit, or `git stash -u`, before running them.
- **`check-action-tracing`** pins the number of raw `warn!`/`error!` and EventHub `warn_log`/`error_log` call sites per file in the action crates. New sites are not allowed: report through `ctx.report`/`ctx.warn` (action-standard §9). If you removed or converted sites, run `cargo make update-action-tracing-allowlist` and commit the updated `tools/action-tracing-allowlist.txt` with the change.
- **A PR with merge conflicts runs no CI at all.** GitHub can't build its merge commit, so required checks sit at "waiting for status to be reported". Check `gh pr view <n> --json mergeable` before debugging CI.

## 4. Merging main into an engine branch

Generated files (the `schema/actions*.json` family and the other schemas `check-schema` regenerates, plus `docs/mdbook/src/action.md`), `Cargo.toml`, `Cargo.lock` and the test crates' `Cargo.toml` versions (`testing/workflow-tests`, `testing/plateau-tiles-test`) conflict whenever another engine PR lands.

1. Don't hand-merge generated files. Take either side, then regenerate: `cargo make schema-base && cargo make schema-translated && cargo make schema-feature`. Hand-merge only the sources, such as `schema/i18n/actions/*.json`.
2. Set the version one patch above main's: take main's `Cargo.toml` version, then `cargo set-version --bump patch`.
3. Before pushing, run `git fetch origin main && git log HEAD..origin/main --oneline`. If main moved again while you were resolving, repeat.

## 5. Working in parallel

Several chats or people working in one checkout will trip over each other's branches. Use a separate worktree per branch (`git worktree add ../reearth-flow-<topic> -b <branch> origin/main`). Each worktree has its own `target/` and pays for a full engine build, so remove worktrees once their PR merges.

## 6. Write the PR description

Use the sections of `.github/pull_request_template.md`. The title follows conventional commits like recent PRs on main (`fix(engine): ...`); `pr.yml` fails a subject that starts with a capital letter.

- **What this changes.** What the change does, what it breaks (action parameters, ports, output format) and what is out of scope. Link the issue or Notion ticket.
- **Fixes a regression from.** The PR that introduced the bug (`#1234`). Find it with `git log` or `git blame` on the lines you fixed. Otherwise write "none".
- **Evidence.** How you know the change does what it says. CI's results already show on the PR, so don't paste output from section 2's checks.
  - For a fix, name the test that fails on main and passes on this branch, and paste the result line from both runs. If no test can show it, say how you reproduced the bug and how you confirmed it's gone.
  - For new or changed behaviour, name the tests that pin it. For behaviour no test covers, paste what you ran and its real output, trimmed, such as `cargo run --package reearth-flow-cli -- run --workflow <file>.yml` and the features it wrote.
  - For geometry, passing PLATEAU tests don't show it is correct on general input. Say what you compared against, such as PostGIS or GEOS on the same input.
  - Don't write "tests pass" or "verified".
- **Not checked.** What you didn't verify and why, such as input types you didn't try or behaviour that only shows on GCP Batch. Write "nothing" only if that is true.
- **Sensitive areas.** Tick every box that applies, usually "Engine actions, execution or geometry behaviour" and "Action schema or i18n".
- **Review focus.** Where a reviewer should look hardest, such as a change to an action's output or to execution order.

Describe the finished change only, not how it was developed. No AI attribution.
