---
name: ui-pr
description: Get a UI change ready for review and keep it green. Covers every check UI CI runs and how to run it locally, the generated files and translations that must travel with a change, what cannot be verified before merge, and how to fill in the PR description. Use before opening or updating a PR that touches ui/, or when UI CI fails.
user-invocable: true
---

# UI PR checklist

Commands run from `ui/` unless stated. The checks are defined in `.github/workflows/ci_ui.yml`, and the path filters in `.github/workflows/ci.yml` decide when they run. Check there if anything below looks out of date.

## 1. Run what CI runs

UI CI runs when a PR touches `ui/**` or `engine/schema/feature-intermediate.schema.json`. It installs with `yarn install --immutable`, then runs:

```bash
cmp ../engine/schema/feature-intermediate.schema.json src/lib/intermediateData/feature-intermediate.schema.json
yarn type
yarn lint
yarn format:check
yarn test --run          # CI runs `yarn coverage`: the same Vitest suite, with coverage
yarn i18n --fail-on-update
```

The test suite takes a few minutes. While iterating, pass a path to run only what you touched (`yarn test --run src/features/Editor`), then run the whole suite once before pushing.

CI also runs `validate-nginx-config`, a reusable workflow from `reearth/actions` that checks the nginx templates in `docker/`. It has no local equivalent; if you changed `docker/`, read its result on the PR.

On a PR to main, CI also builds the production image (`yarn build` inside `ui/Dockerfile`) and deploys a preview (section 4).

## 2. Checks that fail for non-obvious reasons

- **`yarn i18n --fail-on-update`** fails when a `t("...")` key was added or removed and the locale files weren't re-extracted. Run `yarn i18n` and commit `src/lib/i18n/locales/*.json`. It adds new keys as `""` to all five files and drops unused ones.
- **`yarn type` fails after adding or renaming a route** until `src/routeTree.gen.ts` is regenerated. The TanStack Router Vite plugin writes it: run `yarn start`, wait for the dev server, stop it and commit the file. `yarn build` can't do it for you, because it runs `tsc` before `vite build`.
- **The schema copy check** compares bytes. When the engine changes `feature-intermediate.schema.json`, copy it (`cp ../engine/schema/feature-intermediate.schema.json src/lib/intermediateData/`). Never format the copy; `.prettierignore` excludes it for that reason.
- **`src/lib/schemaForm/corpus.test.ts` reads `../engine/schema/actions.json`**, but UI CI doesn't run when only that file changes. An engine PR can break this test without anyone noticing, and the next UI PR goes red. If it fails in code you didn't touch, run it on `origin/main` to confirm. Fix the compiler, not the assertion (`ui/AGENTS.md`).
- **`yarn install --immutable` fails on a stale lockfile.** Commit `yarn.lock` with every `package.json` change. Dependencies are pinned to exact versions.
- **A PR with merge conflicts runs no CI at all.** Required checks sit at "waiting for status to be reported". Check `gh pr view <n> --json mergeable` before debugging CI.

## 3. Changes that travel together

- **GraphQL schema.** When `server/api/gql/*.graphql` changed, in your PR or on main since you branched, run `yarn gql` and commit `src/lib/gql/__gen__/`. CI doesn't check this. A stale copy shows up as type errors at best. The server side is in the `server-pr` skill.
- **New or changed user-facing text.** Wrap it in `t()`, run `yarn i18n`, then translate the new keys in `ja.json`, `es.json`, `fr.json` and `zh.json`. `en.json` can stay `""` because the key is the English text. `ja.json` has no empty values; keep it that way.
- **Routes.** Commit the regenerated `src/routeTree.gen.ts` (section 2).
- **Playwright page objects.** If you change a flow, dialog or visible text that `e2e/pages/` or `e2e/tests/` relies on, update them in the same PR. Nothing checks this until the nightly run.
- **FlowExpr editor.** Engine language changes need all five lists in `flowExprConstants.ts` updated (`ui/AGENTS.md`).

Never hand-edit `src/lib/gql/__gen__/` or `src/routeTree.gen.ts`; regenerate them. `.claude/settings.json` denies agents edits to both.

## 4. What you can't verify before merge

- **Preview deployment.** A PR to main that touches the UI gets a Cloud Run preview tagged `pr-<number>`. The `deploy-ui-pr` job posts its URL as a PR comment. Only the UI comes from the PR; the API, websocket server and engine are the deployed ones. GraphQL subscriptions don't work in previews, so you can't start or follow a job run there.
- **Playwright.** `e2e_ui.yml` runs daily on a schedule, or by manual dispatch, against one shared environment with stored credentials. It never runs on a PR. `e2e/` has its own `package.json` and uses npm.
- **Job execution.** Anything that runs a workflow needs GCP Batch, Pub/Sub and GCS, so it can only be checked after deploy.
- **Browsers and screen sizes.** Say which ones you checked.

Put whatever applies under Not checked in the PR description.

## 5. Write the PR description

Use the sections of `.github/pull_request_template.md`. The title follows conventional commits like recent PRs on main (`fix(ui): ...`); `pr.yml` fails a subject that starts with a capital letter.

- **What this changes.** What the change does, what it breaks and what is out of scope. Link the issue or Notion ticket.
- **Fixes a regression from.** The PR that introduced the bug (`#1234`). Find it with `git log` or `git blame` on the lines you fixed. Otherwise write "none".
- **Evidence.** How you know the change does what it says. CI's results already show on the PR, so don't paste output from section 1's checks.
  - For a fix, name the test that fails on main and passes on this branch, and paste the result line from both runs. If no test can show it, say how you reproduced the bug and how you confirmed it's gone.
  - For new behaviour, name the tests that pin it.
  - For visible changes, the author attaches screenshots or a recording. An agent can't attach them, so list for the author what to capture: which screen, which state, light and dark theme if colours changed.
  - Don't write "tests pass" or "verified".
- **Not checked.** Everything from section 4 that applies. Write "nothing" only if that is true.
- **Sensitive areas.** Tick every box that applies. For the UI that usually means the Yjs document layer (`ui/src/lib/yjs/`).
- **Review focus.** Where a reviewer should look hardest, such as a state change that affects collaboration or a component shared across features.

Describe the finished change only, not how it was developed. No AI attribution.
