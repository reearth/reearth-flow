## What this changes

<!-- What the change does, what it breaks, and what is out of scope. Link the issue or Notion ticket. -->

## Fixes a regression from

<!-- If this fixes a bug introduced by an earlier PR, name it (#1234). Otherwise write "none". -->

## Evidence

<!-- How you know the change works. CI results already show on the PR, so don't repeat them. For a fix, name the test that fails on main and passes here. Otherwise give the commands you ran and the relevant lines of their output, copied as-is rather than retold, with anything long in a <details> block. Screenshots or recordings for UI changes. -->

## Not checked

<!-- What you did not verify and why, such as "needs real GCP" or "Chrome only". Write "nothing" only if that is true. -->

## Sensitive areas

<!-- Tick every area this PR touches. A ticked box needs a reviewer who knows that area. -->

- [ ] DB schema or migrations (`server/db/`), or a data migration
- [ ] Auth, RBAC or permissions, including a permission check in any file
- [ ] GCP gateways (Batch, Pub/Sub, GCS, Scheduler), deploy or IAM config, or an env var that needs an infrastructure change
- [ ] Secrets or credentials
- [ ] Shared Yjs document: code in any file that writes to it, or that converts it to or from the engine workflow
- [ ] Contract between components: GraphQL schema, Pub/Sub messages, Redis keys, websocket protocol or workflow JSON
- [ ] Renames or removes an action, port or parameter that saved workflows use
- [ ] Engine actions, execution or geometry behaviour
- [ ] CI, CODEOWNERS or top-level agent instructions (`/AGENTS.md`, `/CLAUDE.md`, `.claude/`)

## Review focus

<!-- Where the reviewer should look hardest. -->
