---
name: add-action
description: Step-by-step guide for adding or modifying a Rust action in the engine. Use when creating a new SourceFactory, ProcessorFactory, or SinkFactory, registering an action, changing an action's parameters, ports or user-facing text, or updating action schemas and i18n files.
user-invocable: true
---

# Add or Modify an Engine Action

Before proceeding, read the [Action Standard](../../../engine/dev-docs/action-standard.md). It governs names, descriptions, parameter titles and descriptions, port names, and tags, all of which are user-facing. Apply it while completing the steps below.

All commands run from `engine/`.

## Steps

1. Create a factory struct implementing the appropriate trait (`SourceFactory`, `ProcessorFactory`, or `SinkFactory`)
2. Define the parameter struct with `serde` + `schemars` derives. Doc comments (`/// # Title` then `/// description`) become the English title and description; enum variants get their own doc comments (standard §3.4). Parameters appear in the UI in struct field order.
3. Implement the `build()` method returning the action instance
4. Register the factory in the appropriate mapping file
5. Run `cargo make schema-base`. It regenerates `schema/actions.json` (the English source) and adds any new keys to `schema/i18n/actions/{es,fr,ja,zh}.json`.
6. Translate the new or changed values in each `schema/i18n/actions/{lang}.json` (see below)
7. Run `cargo make schema-base` again. It must change nothing; if it reorders your edits, keep its output.
8. Run `cargo make schema-translated`. It generates `schema/actions_{lang}.json` and `docs/mdbook/src/action.md`.
9. If the action is listed in `server/api/internal/app/base_actions.go`, run `go test ./internal/app/` from `server/api`. `TestBaseActionsAreTranslatedToJapanese` fails when a listed action shows English in `actions_ja.json` (standard §7.2).

Before opening the PR, use the `engine-pr` skill for the version bump and the full set of CI checks.

## How the i18n files behave

**Never edit generated files** (`schema/actions.json`, `schema/actions_{lang}.json`, `docs/mdbook/src/action.md`); regenerate them. English comes straight from `actions.json`; there is no `en.json`.

`schema-base` reconciles each language file: it adds missing keys, removes stale ones, and **never overwrites an existing value**. That has three consequences:

- **A new key is seeded with the English text.** It looks finished but isn't translated, and `check-schema` only confirms the generated files match their sources, so CI won't notice outside the palette test in step 9.
- **Changing English text in Rust doesn't update any language file.** Each one keeps its old value, and that value wins over the new English. Update the entry in every language, or delete it so `schema-base` re-seeds it from the new English, then translate it. The action `description` is the exception: it is never re-seeded, so update it by hand.
- **Key order is fixed by the generator** (keys alphabetical, actions sorted by name). Edit values in place rather than adding or moving keys by hand; `check-schema` fails on any order the generator wouldn't produce.

**A new action's own `description` is never seeded.** Add `"description"` right after `"name"` in each language file, then run `schema-base` again. `"name"` is the lookup key, so it must stay the English action name; never translate it.

When renaming user-facing wording across actions, search for the translated wording too. A search for the English text finds only the languages still holding an English placeholder and misses real translations.

To confirm a translation actually reaches the UI, find its key in `schema/i18n/actions/ja.json`. Don't judge by the schema's shape: some shapes can't be translated at all (standard §3.4).

Each i18n entry supports:

```json
{
  "name": "My Action",
  "description": "Translated action description",
  "parameterI18n": {
    "": { "title": "Translated parameter block title" },
    "someProperty": { "title": "Translated title", "description": "Translated description" }
  },
  "definitionI18n": {
    "SomeDefinition": {
      "fieldName": { "title": "Translated title" }
    }
  },
  "enumI18n": {
    "SomeEnum": {
      "someVariant": { "title": "Translated variant title", "description": "Translated variant description" }
    }
  }
}
```

- `parameterI18n`: keys are top-level parameter property names; the `""` key is the parameter block itself
- `definitionI18n`: keys are definition names, values map property name → i18n
- `enumI18n`: keys are enum definition names, values map variant key → i18n. A variant that carries fields can also have a nested `properties` map for those fields.
- Property names are the Rust field names after camelCase conversion

## Changing ports or parameters

- **Renaming or removing a port:** search the workflow fixtures for the old name (`fromPort:` / `toPort:` under `runtime/examples/fixture/`, which the `testing/` suites also run) and update them, plus any expected outputs under `testing/data/testcases/` that mention it. Keep replacements scoped to the action's own edges, since other actions often share port names.
- **Changing a parameter's type, default, or whether it's required:** search the same fixtures for the action and update their `with:` blocks.
- **Some fixtures are generated.** `workflow/{data-convert,quality-check}/plateau4/NN-*.yml` and `workflow/solar-radiation/solar-radiation.yml` are built from `NN-*/workflow.yml` (and `solar-radiation/workflow.yml`) plus the graph files they include. Edit those sources, then run `cargo make generate-examples-cms-workflow` (needs `cargo install yaml-include`).
- Check with `cargo make test-qc` and `cargo make test-conv`; the tile tests run these fixtures too.
- **Renaming an action, port, or parameter:** also search `ui/e2e/` and update its specs and workflow fixtures. That suite runs only nightly, so PR CI won't catch the break.
