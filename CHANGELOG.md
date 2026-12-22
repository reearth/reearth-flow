# Changelog

All notable changes to this project will be documented in this file.

## 0.1.0-beta.3 - 2026-12-22

### Server

#### 🚀 Features

- Send CMS runs&[#39](https://github.com/reearth/reearth-flow/pull/39); webhook and report why a job failed ([#2864](https://github.com/reearth/reearth-flow/pull/2864)) [`be9cd9`](https://github.com/reearth/reearth-flow/commit/be9cd9)
- Add ListProjectVariables to the internal API ([#2877](https://github.com/reearth/reearth-flow/pull/2877)) [`3e2d3f`](https://github.com/reearth/reearth-flow/commit/3e2d3f)
- Run view renders in the background and let a second request join them ([#2840](https://github.com/reearth/reearth-flow/pull/2840)) [`7aee12`](https://github.com/reearth/reearth-flow/commit/7aee12)
- Move node diagnostics to Postgres and remove Flow&[#39](https://github.com/reearth/reearth-flow/pull/39);s MongoDB code ([#2784](https://github.com/reearth/reearth-flow/pull/2784)) [`9b45b7`](https://github.com/reearth/reearth-flow/commit/9b45b7)

#### 🔧 Bug Fixes

- Build the Go servers with Go 1.26.12 ([#2932](https://github.com/reearth/reearth-flow/pull/2932)) [`3145ae`](https://github.com/reearth/reearth-flow/commit/3145ae)
- Finalize jobs from a Pub&#x2F;Sub push of their completion event ([#2825](https://github.com/reearth/reearth-flow/pull/2825)) [`2c9c80`](https://github.com/reearth/reearth-flow/commit/2c9c80)
- Bump golang.org&#x2F;x&#x2F;net to v0.64.0 in websocket-go ([#2905](https://github.com/reearth/reearth-flow/pull/2905)) [`a56e7d`](https://github.com/reearth/reearth-flow/commit/a56e7d)
- Restore the nightly API and subscriber deploys ([#2898](https://github.com/reearth/reearth-flow/pull/2898)) [`fa2015`](https://github.com/reearth/reearth-flow/commit/fa2015)
- Make storing each relayed edit once opt-in ([#2850](https://github.com/reearth/reearth-flow/pull/2850)) [`ea9e7d`](https://github.com/reearth/reearth-flow/commit/ea9e7d)
- Send Content-Length on file downloads ([#2852](https://github.com/reearth/reearth-flow/pull/2852)) [`7bf139`](https://github.com/reearth/reearth-flow/commit/7bf139)
- Deliver every live log to job subscribers ([#2839](https://github.com/reearth/reearth-flow/pull/2839)) [`fc325e`](https://github.com/reearth/reearth-flow/commit/fc325e)
- Keep a job&[#39](https://github.com/reearth/reearth-flow/pull/39);s monitoring loop alive across resubscribes ([#2832](https://github.com/reearth/reearth-flow/pull/2832)) [`c11a98`](https://github.com/reearth/reearth-flow/commit/c11a98)

#### Miscellaneous Tasks

- Bump klauspost&#x2F;compress to v1.20.2 ([#2897](https://github.com/reearth/reearth-flow/pull/2897)) [`e415df`](https://github.com/reearth/reearth-flow/commit/e415df)

### Misc

#### Miscellaneous Tasks

- Update CodeRabbit config for the current repo ([#2930](https://github.com/reearth/reearth-flow/pull/2930)) [`2752df`](https://github.com/reearth/reearth-flow/commit/2752df)
- Assign code owners to sensitive paths and widen the PR checklist ([#2927](https://github.com/reearth/reearth-flow/pull/2927)) [`8dcc68`](https://github.com/reearth/reearth-flow/commit/8dcc68)
- Add ui-pr and server-pr skills ([#2917](https://github.com/reearth/reearth-flow/pull/2917)) [`4f3f73`](https://github.com/reearth/reearth-flow/commit/4f3f73)
- Ask PRs for evidence, regression links and sensitive areas ([#2913](https://github.com/reearth/reearth-flow/pull/2913)) [`016bcd`](https://github.com/reearth/reearth-flow/commit/016bcd)
- Update module github.com&#x2F;labstack&#x2F;echo&#x2F;v5 to v5.4.1 [security] ([#2794](https://github.com/reearth/reearth-flow/pull/2794)) [`e69332`](https://github.com/reearth/reearth-flow/commit/e69332)
- Update module github.com&#x2F;labstack&#x2F;echo&#x2F;v4 to v4.16.3 [security] ([#2793](https://github.com/reearth/reearth-flow/pull/2793)) [`d27ea9`](https://github.com/reearth/reearth-flow/commit/d27ea9)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;exporters&#x2F;otlp&#x2F;otlptrace&#x2F;otlptracegrpc to v1.45.0 [security] ([#2797](https://github.com/reearth/reearth-flow/pull/2797)) [`38feb6`](https://github.com/reearth/reearth-flow/commit/38feb6)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;exporters&#x2F;otlp&#x2F;otlptrace to v1.45.0 [security] ([#2796](https://github.com/reearth/reearth-flow/pull/2796)) [`63b163`](https://github.com/reearth/reearth-flow/commit/63b163)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;sdk to v1.47.0 [security] ([#2798](https://github.com/reearth/reearth-flow/pull/2798)) [`f23106`](https://github.com/reearth/reearth-flow/commit/f23106)
- Update module go.mongodb.org&#x2F;mongo-driver to v1.17.7 [security] ([#2791](https://github.com/reearth/reearth-flow/pull/2791)) [`f5106b`](https://github.com/reearth/reearth-flow/commit/f5106b)
- Update module github.com&#x2F;jackc&#x2F;pgx&#x2F;v5 to v5.9.2 [security] ([#2792](https://github.com/reearth/reearth-flow/pull/2792)) [`b59f1c`](https://github.com/reearth/reearth-flow/commit/b59f1c)
- Update module github.com&#x2F;go-jose&#x2F;go-jose&#x2F;v4 to v4.1.6 [security] ([#2789](https://github.com/reearth/reearth-flow/pull/2789)) [`59e341`](https://github.com/reearth/reearth-flow/commit/59e341)
- Update module github.com&#x2F;klauspost&#x2F;compress to v1.18.7 [security] ([#2790](https://github.com/reearth/reearth-flow/pull/2790)) [`759764`](https://github.com/reearth/reearth-flow/commit/759764)
- Update dependency golangci&#x2F;golangci-lint to v2.15.0 ([#2810](https://github.com/reearth/reearth-flow/pull/2810)) [`6feeb5`](https://github.com/reearth/reearth-flow/commit/6feeb5)
- Update actions&#x2F;create-github-app-token action to v3 ([#2814](https://github.com/reearth/reearth-flow/pull/2814)) [`6bb52f`](https://github.com/reearth/reearth-flow/commit/6bb52f)
- Update actions&#x2F;labeler action to v7 ([#2859](https://github.com/reearth/reearth-flow/pull/2859)) [`ac639c`](https://github.com/reearth/reearth-flow/commit/ac639c)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;trace to v1.47.0 [security] ([#2799](https://github.com/reearth/reearth-flow/pull/2799)) [`8b7121`](https://github.com/reearth/reearth-flow/commit/8b7121)
- Update module golang.org&#x2F;x&#x2F;crypto to v0.52.0 [security] ([#2800](https://github.com/reearth/reearth-flow/pull/2800)) [`ecdac6`](https://github.com/reearth/reearth-flow/commit/ecdac6)
- Update module google.golang.org&#x2F;grpc to v1.83.2 [security] ([#2841](https://github.com/reearth/reearth-flow/pull/2841)) [`5ae203`](https://github.com/reearth/reearth-flow/commit/5ae203)
- Update module google.golang.org&#x2F;grpc to v1.83.1 [security] ([#2802](https://github.com/reearth/reearth-flow/pull/2802)) [`cbfbaa`](https://github.com/reearth/reearth-flow/commit/cbfbaa)
- Share Claude Code settings, skills and up-to-date agent docs ([#2822](https://github.com/reearth/reearth-flow/pull/2822)) [`4673be`](https://github.com/reearth/reearth-flow/commit/4673be)

#### 

- Update CODEOWNERS [`0d318a`](https://github.com/reearth/reearth-flow/commit/0d318a)

### api

#### 🔧 Bug Fixes

- Accept wildcard origins on the GraphQL websocket ([#2921](https://github.com/reearth/reearth-flow/pull/2921)) [`675d0c`](https://github.com/reearth/reearth-flow/commit/675d0c)

#### Miscellaneous Tasks

- Hide the CityGML 3 Writer from the palette until its 3.0 output is complete ([#2923](https://github.com/reearth/reearth-flow/pull/2923)) [`3ea686`](https://github.com/reearth/reearth-flow/commit/3ea686)
- Hide the PLATEAU destination mesh code extractors from the palette ([#2902](https://github.com/reearth/reearth-flow/pull/2902)) [`c4923e`](https://github.com/reearth/reearth-flow/commit/c4923e)

### ci

#### 🔧 Bug Fixes

- Create test data symlinks on fetch to unblock CI ([#2869](https://github.com/reearth/reearth-flow/pull/2869)) [`412236`](https://github.com/reearth/reearth-flow/commit/412236)

### engine

#### 🚀 Features

- Implement PLATEAU6 data-convert underground building workflow ([#2908](https://github.com/reearth/reearth-flow/pull/2908)) [`d4d327`](https://github.com/reearth/reearth-flow/commit/d4d327)
- Add PLATEAU 6 space-boundary geometry dimension rule ([#2920](https://github.com/reearth/reearth-flow/pull/2920)) [`2e7c6b`](https://github.com/reearth/reearth-flow/commit/2e7c6b)
- CityGML 3 Writer phase 3a, hierarchy and interiors ([#2895](https://github.com/reearth/reearth-flow/pull/2895)) [`36bd8c`](https://github.com/reearth/reearth-flow/commit/36bd8c)
- CityGML 3 Writer phase 2, attributes, nested value checks and the 2.0 version stamp ([#2889](https://github.com/reearth/reearth-flow/pull/2889)) [`3d8cfb`](https://github.com/reearth/reearth-flow/commit/3d8cfb)
- Add BuildingRoom spatial attribute check for PLATEAU 6 ([#2911](https://github.com/reearth/reearth-flow/pull/2911)) [`f55f39`](https://github.com/reearth/reearth-flow/commit/f55f39)
- PLATEAU6 data-convert 07 tun&#x2F;cons parts ([#2896](https://github.com/reearth/reearth-flow/pull/2896)) [`c836aa`](https://github.com/reearth/reearth-flow/commit/c836aa)
- Write CityGML object groups from the CityGML Writer ([#2676](https://github.com/reearth/reearth-flow/pull/2676)) [`befb9a`](https://github.com/reearth/reearth-flow/commit/befb9a)
- JP Standard Grid Accumulator redesign and JP Mesh Code Replacer ([#2586](https://github.com/reearth/reearth-flow/pull/2586)) [`4e99d9`](https://github.com/reearth/reearth-flow/commit/4e99d9)
- Add PLATEAU6.RuleBasedValidator for model constraint checks ([#2888](https://github.com/reearth/reearth-flow/pull/2888)) [`4092a6`](https://github.com/reearth/reearth-flow/commit/4092a6)
- Add the CityGML 3 Writer, with CityGML 3.0 output as a preview ([#2872](https://github.com/reearth/reearth-flow/pull/2872)) [`780c31`](https://github.com/reearth/reearth-flow/commit/780c31)
- PLATEAU6 data-convert 07-brid-tun-cons workflow (bridge) ([#2768](https://github.com/reearth/reearth-flow/pull/2768)) [`2eac33`](https://github.com/reearth/reearth-flow/commit/2eac33)

#### 🔧 Bug Fixes

- Move to fastxml 0.13 and quick-xml 0.42 ([#2914](https://github.com/reearth/reearth-flow/pull/2914)) [`424657`](https://github.com/reearth/reearth-flow/commit/424657)
- Update the PLATEAU 6 C07 and L-bldg-06 quality checks ([#2910](https://github.com/reearth/reearth-flow/pull/2910)) [`ac5af9`](https://github.com/reearth/reearth-flow/commit/ac5af9)
- Resolve Dependabot alerts and cargo audit advisories ([#2909](https://github.com/reearth/reearth-flow/pull/2909)) [`459712`](https://github.com/reearth/reearth-flow/commit/459712)

#### ⚡️ Performance

- Upload rendered view files concurrently ([#2843](https://github.com/reearth/reearth-flow/pull/2843)) [`6e817b`](https://github.com/reearth/reearth-flow/commit/6e817b)

#### 🧪 Testing

- Restore the PLATEAU tests in CI ([#2848](https://github.com/reearth/reearth-flow/pull/2848)) [`8f0ca3`](https://github.com/reearth/reearth-flow/commit/8f0ca3)
- Skip tile output tests whose test data was removed ([#2845](https://github.com/reearth/reearth-flow/pull/2845)) [`8548b6`](https://github.com/reearth/reearth-flow/commit/8548b6)

#### Miscellaneous Tasks

- Glob the default tile test list ([#2883](https://github.com/reearth/reearth-flow/pull/2883)) [`0bc236`](https://github.com/reearth/reearth-flow/commit/0bc236)
- Upgrade PROJ to 9.9.0 ([#2884](https://github.com/reearth/reearth-flow/pull/2884)) [`30f863`](https://github.com/reearth/reearth-flow/commit/30f863)
- Replace yaml-include library with expand_yaml_includes ([#2876](https://github.com/reearth/reearth-flow/pull/2876)) [`e32585`](https://github.com/reearth/reearth-flow/commit/e32585)

### server, ui

#### 🚀 Features

- Measure opened debug runs against the workflow they ran ([#2847](https://github.com/reearth/reearth-flow/pull/2847)) [`f00122`](https://github.com/reearth/reearth-flow/commit/f00122)
- Count workflow variable changes as project edits ([#2833](https://github.com/reearth/reearth-flow/pull/2833)) [`249d5f`](https://github.com/reearth/reearth-flow/commit/249d5f)
- Switch between debug runs without losing your own ([#2842](https://github.com/reearth/reearth-flow/pull/2842)) [`30ab56`](https://github.com/reearth/reearth-flow/commit/30ab56)
- Add workspace pictures&#x2F;avatars to flow ([#2830](https://github.com/reearth/reearth-flow/pull/2830)) [`5108e8`](https://github.com/reearth/reearth-flow/commit/5108e8)

#### 🔧 Bug Fixes

- List each person&[#39](https://github.com/reearth/reearth-flow/pull/39);s latest debug run however old ([#2860](https://github.com/reearth/reearth-flow/pull/2860)) [`d2036c`](https://github.com/reearth/reearth-flow/commit/d2036c)
- List each person&[#39](https://github.com/reearth/reearth-flow/pull/39);s latest debug run under a playlist icon ([#2844](https://github.com/reearth/reearth-flow/pull/2844)) [`f2bd7c`](https://github.com/reearth/reearth-flow/commit/f2bd7c)

### ui

#### 🚀 Features

- Add drag-drop-file upload ([#2916](https://github.com/reearth/reearth-flow/pull/2916)) [`957d67`](https://github.com/reearth/reearth-flow/commit/957d67)
- Add fuzzy search to action search and canvas search ([#2887](https://github.com/reearth/reearth-flow/pull/2887)) [`b286d2`](https://github.com/reearth/reearth-flow/commit/b286d2)
- Match the view map to the theme and use credited satellite imagery ([#2856](https://github.com/reearth/reearth-flow/pull/2856)) [`bff369`](https://github.com/reearth/reearth-flow/commit/bff369)
- Show render time only on slow view renders ([#2853](https://github.com/reearth/reearth-flow/pull/2853)) [`77041b`](https://github.com/reearth/reearth-flow/commit/77041b)

#### 🔧 Bug Fixes

- Resolve open Dependabot alerts and sanitize rich-text output ([#2907](https://github.com/reearth/reearth-flow/pull/2907)) [`c230d0`](https://github.com/reearth/reearth-flow/commit/c230d0)
- Attribute placeholder light theme fix ([#2901](https://github.com/reearth/reearth-flow/pull/2901)) [`1105f1`](https://github.com/reearth/reearth-flow/commit/1105f1)
- Align theme styles and add FLOW Icon to navigation ([#2900](https://github.com/reearth/reearth-flow/pull/2900)) [`ccd265`](https://github.com/reearth/reearth-flow/commit/ccd265)
- Allow for dropdown scrolling ([#2885](https://github.com/reearth/reearth-flow/pull/2885)) [`1094d2`](https://github.com/reearth/reearth-flow/commit/1094d2)
- Stack the editor toolbar vertically when the window is narrow ([#2882](https://github.com/reearth/reearth-flow/pull/2882)) [`60c021`](https://github.com/reearth/reearth-flow/commit/60c021)
- Require alias field for project creation ([#2866](https://github.com/reearth/reearth-flow/pull/2866)) [`38caf1`](https://github.com/reearth/reearth-flow/commit/38caf1)
- Ensure the edge staleness state is  the same across users ([#2862](https://github.com/reearth/reearth-flow/pull/2862)) [`7996b0`](https://github.com/reearth/reearth-flow/commit/7996b0)
- Fly Zoom to where the map draws a row ([#2849](https://github.com/reearth/reearth-flow/pull/2849)) [`58d4a5`](https://github.com/reearth/reearth-flow/commit/58d4a5)
- Keep each project&[#39](https://github.com/reearth/reearth-flow/pull/39);s debug run in its own IndexedDB record ([#2831](https://github.com/reearth/reearth-flow/pull/2831)) [`a68530`](https://github.com/reearth/reearth-flow/commit/a68530)

#### Miscellaneous Tasks

- December package updates 2 ([#2919](https://github.com/reearth/reearth-flow/pull/2919)) [`135910`](https://github.com/reearth/reearth-flow/commit/135910)
- Update react-flow package and associated files ([#2817](https://github.com/reearth/reearth-flow/pull/2817)) [`21091d`](https://github.com/reearth/reearth-flow/commit/21091d)
- December dep updates ([#2863](https://github.com/reearth/reearth-flow/pull/2863)) [`1d2b62`](https://github.com/reearth/reearth-flow/commit/1d2b62)

### 

#### Miscellaneous Tasks

- Update CodeRabbit config for the current repo ([#2930](https://github.com/reearth/reearth-flow/pull/2930)) [`2752df`](https://github.com/reearth/reearth-flow/commit/2752df)
- Assign code owners to sensitive paths and widen the PR checklist ([#2927](https://github.com/reearth/reearth-flow/pull/2927)) [`8dcc68`](https://github.com/reearth/reearth-flow/commit/8dcc68)
- Add ui-pr and server-pr skills ([#2917](https://github.com/reearth/reearth-flow/pull/2917)) [`4f3f73`](https://github.com/reearth/reearth-flow/commit/4f3f73)
- Ask PRs for evidence, regression links and sensitive areas ([#2913](https://github.com/reearth/reearth-flow/pull/2913)) [`016bcd`](https://github.com/reearth/reearth-flow/commit/016bcd)
- Update module github.com&#x2F;labstack&#x2F;echo&#x2F;v5 to v5.4.1 [security] ([#2794](https://github.com/reearth/reearth-flow/pull/2794)) [`e69332`](https://github.com/reearth/reearth-flow/commit/e69332)
- Update module github.com&#x2F;labstack&#x2F;echo&#x2F;v4 to v4.16.3 [security] ([#2793](https://github.com/reearth/reearth-flow/pull/2793)) [`d27ea9`](https://github.com/reearth/reearth-flow/commit/d27ea9)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;exporters&#x2F;otlp&#x2F;otlptrace&#x2F;otlptracegrpc to v1.45.0 [security] ([#2797](https://github.com/reearth/reearth-flow/pull/2797)) [`38feb6`](https://github.com/reearth/reearth-flow/commit/38feb6)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;exporters&#x2F;otlp&#x2F;otlptrace to v1.45.0 [security] ([#2796](https://github.com/reearth/reearth-flow/pull/2796)) [`63b163`](https://github.com/reearth/reearth-flow/commit/63b163)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;sdk to v1.47.0 [security] ([#2798](https://github.com/reearth/reearth-flow/pull/2798)) [`f23106`](https://github.com/reearth/reearth-flow/commit/f23106)
- Update module go.mongodb.org&#x2F;mongo-driver to v1.17.7 [security] ([#2791](https://github.com/reearth/reearth-flow/pull/2791)) [`f5106b`](https://github.com/reearth/reearth-flow/commit/f5106b)
- Update module github.com&#x2F;jackc&#x2F;pgx&#x2F;v5 to v5.9.2 [security] ([#2792](https://github.com/reearth/reearth-flow/pull/2792)) [`b59f1c`](https://github.com/reearth/reearth-flow/commit/b59f1c)
- Update module github.com&#x2F;go-jose&#x2F;go-jose&#x2F;v4 to v4.1.6 [security] ([#2789](https://github.com/reearth/reearth-flow/pull/2789)) [`59e341`](https://github.com/reearth/reearth-flow/commit/59e341)
- Update module github.com&#x2F;klauspost&#x2F;compress to v1.18.7 [security] ([#2790](https://github.com/reearth/reearth-flow/pull/2790)) [`759764`](https://github.com/reearth/reearth-flow/commit/759764)
- Update dependency golangci&#x2F;golangci-lint to v2.15.0 ([#2810](https://github.com/reearth/reearth-flow/pull/2810)) [`6feeb5`](https://github.com/reearth/reearth-flow/commit/6feeb5)
- Update actions&#x2F;create-github-app-token action to v3 ([#2814](https://github.com/reearth/reearth-flow/pull/2814)) [`6bb52f`](https://github.com/reearth/reearth-flow/commit/6bb52f)
- Update actions&#x2F;labeler action to v7 ([#2859](https://github.com/reearth/reearth-flow/pull/2859)) [`ac639c`](https://github.com/reearth/reearth-flow/commit/ac639c)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;trace to v1.47.0 [security] ([#2799](https://github.com/reearth/reearth-flow/pull/2799)) [`8b7121`](https://github.com/reearth/reearth-flow/commit/8b7121)
- Update module golang.org&#x2F;x&#x2F;crypto to v0.52.0 [security] ([#2800](https://github.com/reearth/reearth-flow/pull/2800)) [`ecdac6`](https://github.com/reearth/reearth-flow/commit/ecdac6)
- Update module google.golang.org&#x2F;grpc to v1.83.2 [security] ([#2841](https://github.com/reearth/reearth-flow/pull/2841)) [`5ae203`](https://github.com/reearth/reearth-flow/commit/5ae203)
- Update module google.golang.org&#x2F;grpc to v1.83.1 [security] ([#2802](https://github.com/reearth/reearth-flow/pull/2802)) [`cbfbaa`](https://github.com/reearth/reearth-flow/commit/cbfbaa)
- Share Claude Code settings, skills and up-to-date agent docs ([#2822](https://github.com/reearth/reearth-flow/pull/2822)) [`4673be`](https://github.com/reearth/reearth-flow/commit/4673be)

#### 

- Update CODEOWNERS [`0d318a`](https://github.com/reearth/reearth-flow/commit/0d318a)

## 0.1.0-beta.2 - 2026-12-16

### Server

#### 🚀 Features

- Add ListProjectVariables to the internal API ([#2877](https://github.com/reearth/reearth-flow/pull/2877)) [`3e2d3f`](https://github.com/reearth/reearth-flow/commit/3e2d3f)
- Run view renders in the background and let a second request join them ([#2840](https://github.com/reearth/reearth-flow/pull/2840)) [`7aee12`](https://github.com/reearth/reearth-flow/commit/7aee12)
- Move node diagnostics to Postgres and remove Flow&[#39](https://github.com/reearth/reearth-flow/pull/39);s MongoDB code ([#2784](https://github.com/reearth/reearth-flow/pull/2784)) [`9b45b7`](https://github.com/reearth/reearth-flow/commit/9b45b7)

#### 🔧 Bug Fixes

- Bump golang.org&#x2F;x&#x2F;net to v0.64.0 in websocket-go ([#2905](https://github.com/reearth/reearth-flow/pull/2905)) [`a56e7d`](https://github.com/reearth/reearth-flow/commit/a56e7d)
- Restore the nightly API and subscriber deploys ([#2898](https://github.com/reearth/reearth-flow/pull/2898)) [`fa2015`](https://github.com/reearth/reearth-flow/commit/fa2015)
- Make storing each relayed edit once opt-in ([#2850](https://github.com/reearth/reearth-flow/pull/2850)) [`ea9e7d`](https://github.com/reearth/reearth-flow/commit/ea9e7d)
- Send Content-Length on file downloads ([#2852](https://github.com/reearth/reearth-flow/pull/2852)) [`7bf139`](https://github.com/reearth/reearth-flow/commit/7bf139)
- Deliver every live log to job subscribers ([#2839](https://github.com/reearth/reearth-flow/pull/2839)) [`fc325e`](https://github.com/reearth/reearth-flow/commit/fc325e)
- Keep a job&[#39](https://github.com/reearth/reearth-flow/pull/39);s monitoring loop alive across resubscribes ([#2832](https://github.com/reearth/reearth-flow/pull/2832)) [`c11a98`](https://github.com/reearth/reearth-flow/commit/c11a98)

#### Miscellaneous Tasks

- Bump klauspost&#x2F;compress to v1.20.2 ([#2897](https://github.com/reearth/reearth-flow/pull/2897)) [`e415df`](https://github.com/reearth/reearth-flow/commit/e415df)

### Misc

#### Miscellaneous Tasks

- Update module github.com&#x2F;labstack&#x2F;echo&#x2F;v5 to v5.4.1 [security] ([#2794](https://github.com/reearth/reearth-flow/pull/2794)) [`e69332`](https://github.com/reearth/reearth-flow/commit/e69332)
- Update module github.com&#x2F;labstack&#x2F;echo&#x2F;v4 to v4.16.3 [security] ([#2793](https://github.com/reearth/reearth-flow/pull/2793)) [`d27ea9`](https://github.com/reearth/reearth-flow/commit/d27ea9)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;exporters&#x2F;otlp&#x2F;otlptrace&#x2F;otlptracegrpc to v1.45.0 [security] ([#2797](https://github.com/reearth/reearth-flow/pull/2797)) [`38feb6`](https://github.com/reearth/reearth-flow/commit/38feb6)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;exporters&#x2F;otlp&#x2F;otlptrace to v1.45.0 [security] ([#2796](https://github.com/reearth/reearth-flow/pull/2796)) [`63b163`](https://github.com/reearth/reearth-flow/commit/63b163)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;sdk to v1.47.0 [security] ([#2798](https://github.com/reearth/reearth-flow/pull/2798)) [`f23106`](https://github.com/reearth/reearth-flow/commit/f23106)
- Update module go.mongodb.org&#x2F;mongo-driver to v1.17.7 [security] ([#2791](https://github.com/reearth/reearth-flow/pull/2791)) [`f5106b`](https://github.com/reearth/reearth-flow/commit/f5106b)
- Update module github.com&#x2F;jackc&#x2F;pgx&#x2F;v5 to v5.9.2 [security] ([#2792](https://github.com/reearth/reearth-flow/pull/2792)) [`b59f1c`](https://github.com/reearth/reearth-flow/commit/b59f1c)
- Update module github.com&#x2F;go-jose&#x2F;go-jose&#x2F;v4 to v4.1.6 [security] ([#2789](https://github.com/reearth/reearth-flow/pull/2789)) [`59e341`](https://github.com/reearth/reearth-flow/commit/59e341)
- Update module github.com&#x2F;klauspost&#x2F;compress to v1.18.7 [security] ([#2790](https://github.com/reearth/reearth-flow/pull/2790)) [`759764`](https://github.com/reearth/reearth-flow/commit/759764)
- Update dependency golangci&#x2F;golangci-lint to v2.15.0 ([#2810](https://github.com/reearth/reearth-flow/pull/2810)) [`6feeb5`](https://github.com/reearth/reearth-flow/commit/6feeb5)
- Update actions&#x2F;create-github-app-token action to v3 ([#2814](https://github.com/reearth/reearth-flow/pull/2814)) [`6bb52f`](https://github.com/reearth/reearth-flow/commit/6bb52f)
- Update actions&#x2F;labeler action to v7 ([#2859](https://github.com/reearth/reearth-flow/pull/2859)) [`ac639c`](https://github.com/reearth/reearth-flow/commit/ac639c)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;trace to v1.47.0 [security] ([#2799](https://github.com/reearth/reearth-flow/pull/2799)) [`8b7121`](https://github.com/reearth/reearth-flow/commit/8b7121)
- Update module golang.org&#x2F;x&#x2F;crypto to v0.52.0 [security] ([#2800](https://github.com/reearth/reearth-flow/pull/2800)) [`ecdac6`](https://github.com/reearth/reearth-flow/commit/ecdac6)
- Update module google.golang.org&#x2F;grpc to v1.83.2 [security] ([#2841](https://github.com/reearth/reearth-flow/pull/2841)) [`5ae203`](https://github.com/reearth/reearth-flow/commit/5ae203)
- Update module google.golang.org&#x2F;grpc to v1.83.1 [security] ([#2802](https://github.com/reearth/reearth-flow/pull/2802)) [`cbfbaa`](https://github.com/reearth/reearth-flow/commit/cbfbaa)
- Share Claude Code settings, skills and up-to-date agent docs ([#2822](https://github.com/reearth/reearth-flow/pull/2822)) [`4673be`](https://github.com/reearth/reearth-flow/commit/4673be)

#### 

- Update CODEOWNERS [`0d318a`](https://github.com/reearth/reearth-flow/commit/0d318a)

### ci

#### 🔧 Bug Fixes

- Create test data symlinks on fetch to unblock CI ([#2869](https://github.com/reearth/reearth-flow/pull/2869)) [`412236`](https://github.com/reearth/reearth-flow/commit/412236)

### engine

#### 🚀 Features

- PLATEAU6 data-convert 07 tun&#x2F;cons parts ([#2896](https://github.com/reearth/reearth-flow/pull/2896)) [`c836aa`](https://github.com/reearth/reearth-flow/commit/c836aa)
- Write CityGML object groups from the CityGML Writer ([#2676](https://github.com/reearth/reearth-flow/pull/2676)) [`befb9a`](https://github.com/reearth/reearth-flow/commit/befb9a)
- JP Standard Grid Accumulator redesign and JP Mesh Code Replacer ([#2586](https://github.com/reearth/reearth-flow/pull/2586)) [`4e99d9`](https://github.com/reearth/reearth-flow/commit/4e99d9)
- Add PLATEAU6.RuleBasedValidator for model constraint checks ([#2888](https://github.com/reearth/reearth-flow/pull/2888)) [`4092a6`](https://github.com/reearth/reearth-flow/commit/4092a6)
- Add the CityGML 3 Writer, with CityGML 3.0 output as a preview ([#2872](https://github.com/reearth/reearth-flow/pull/2872)) [`780c31`](https://github.com/reearth/reearth-flow/commit/780c31)
- PLATEAU6 data-convert 07-brid-tun-cons workflow (bridge) ([#2768](https://github.com/reearth/reearth-flow/pull/2768)) [`2eac33`](https://github.com/reearth/reearth-flow/commit/2eac33)

#### ⚡️ Performance

- Upload rendered view files concurrently ([#2843](https://github.com/reearth/reearth-flow/pull/2843)) [`6e817b`](https://github.com/reearth/reearth-flow/commit/6e817b)

#### 🧪 Testing

- Restore the PLATEAU tests in CI ([#2848](https://github.com/reearth/reearth-flow/pull/2848)) [`8f0ca3`](https://github.com/reearth/reearth-flow/commit/8f0ca3)
- Skip tile output tests whose test data was removed ([#2845](https://github.com/reearth/reearth-flow/pull/2845)) [`8548b6`](https://github.com/reearth/reearth-flow/commit/8548b6)

#### Miscellaneous Tasks

- Glob the default tile test list ([#2883](https://github.com/reearth/reearth-flow/pull/2883)) [`0bc236`](https://github.com/reearth/reearth-flow/commit/0bc236)
- Upgrade PROJ to 9.9.0 ([#2884](https://github.com/reearth/reearth-flow/pull/2884)) [`30f863`](https://github.com/reearth/reearth-flow/commit/30f863)
- Replace yaml-include library with expand_yaml_includes ([#2876](https://github.com/reearth/reearth-flow/pull/2876)) [`e32585`](https://github.com/reearth/reearth-flow/commit/e32585)

### server, ui

#### 🚀 Features

- Measure opened debug runs against the workflow they ran ([#2847](https://github.com/reearth/reearth-flow/pull/2847)) [`f00122`](https://github.com/reearth/reearth-flow/commit/f00122)
- Count workflow variable changes as project edits ([#2833](https://github.com/reearth/reearth-flow/pull/2833)) [`249d5f`](https://github.com/reearth/reearth-flow/commit/249d5f)
- Switch between debug runs without losing your own ([#2842](https://github.com/reearth/reearth-flow/pull/2842)) [`30ab56`](https://github.com/reearth/reearth-flow/commit/30ab56)
- Add workspace pictures&#x2F;avatars to flow ([#2830](https://github.com/reearth/reearth-flow/pull/2830)) [`5108e8`](https://github.com/reearth/reearth-flow/commit/5108e8)

#### 🔧 Bug Fixes

- List each person&[#39](https://github.com/reearth/reearth-flow/pull/39);s latest debug run however old ([#2860](https://github.com/reearth/reearth-flow/pull/2860)) [`d2036c`](https://github.com/reearth/reearth-flow/commit/d2036c)
- List each person&[#39](https://github.com/reearth/reearth-flow/pull/39);s latest debug run under a playlist icon ([#2844](https://github.com/reearth/reearth-flow/pull/2844)) [`f2bd7c`](https://github.com/reearth/reearth-flow/commit/f2bd7c)

### ui

#### 🚀 Features

- Add fuzzy search to action search and canvas search ([#2887](https://github.com/reearth/reearth-flow/pull/2887)) [`b286d2`](https://github.com/reearth/reearth-flow/commit/b286d2)
- Match the view map to the theme and use credited satellite imagery ([#2856](https://github.com/reearth/reearth-flow/pull/2856)) [`bff369`](https://github.com/reearth/reearth-flow/commit/bff369)
- Show render time only on slow view renders ([#2853](https://github.com/reearth/reearth-flow/pull/2853)) [`77041b`](https://github.com/reearth/reearth-flow/commit/77041b)

#### 🔧 Bug Fixes

- Attribute placeholder light theme fix ([#2901](https://github.com/reearth/reearth-flow/pull/2901)) [`1105f1`](https://github.com/reearth/reearth-flow/commit/1105f1)
- Align theme styles and add FLOW Icon to navigation ([#2900](https://github.com/reearth/reearth-flow/pull/2900)) [`ccd265`](https://github.com/reearth/reearth-flow/commit/ccd265)
- Allow for dropdown scrolling ([#2885](https://github.com/reearth/reearth-flow/pull/2885)) [`1094d2`](https://github.com/reearth/reearth-flow/commit/1094d2)
- Stack the editor toolbar vertically when the window is narrow ([#2882](https://github.com/reearth/reearth-flow/pull/2882)) [`60c021`](https://github.com/reearth/reearth-flow/commit/60c021)
- Require alias field for project creation ([#2866](https://github.com/reearth/reearth-flow/pull/2866)) [`38caf1`](https://github.com/reearth/reearth-flow/commit/38caf1)
- Ensure the edge staleness state is  the same across users ([#2862](https://github.com/reearth/reearth-flow/pull/2862)) [`7996b0`](https://github.com/reearth/reearth-flow/commit/7996b0)
- Fly Zoom to where the map draws a row ([#2849](https://github.com/reearth/reearth-flow/pull/2849)) [`58d4a5`](https://github.com/reearth/reearth-flow/commit/58d4a5)
- Keep each project&[#39](https://github.com/reearth/reearth-flow/pull/39);s debug run in its own IndexedDB record ([#2831](https://github.com/reearth/reearth-flow/pull/2831)) [`a68530`](https://github.com/reearth/reearth-flow/commit/a68530)

#### Miscellaneous Tasks

- Update react-flow package and associated files ([#2817](https://github.com/reearth/reearth-flow/pull/2817)) [`21091d`](https://github.com/reearth/reearth-flow/commit/21091d)
- December dep updates ([#2863](https://github.com/reearth/reearth-flow/pull/2863)) [`1d2b62`](https://github.com/reearth/reearth-flow/commit/1d2b62)

### 

#### Miscellaneous Tasks

- Update module github.com&#x2F;labstack&#x2F;echo&#x2F;v5 to v5.4.1 [security] ([#2794](https://github.com/reearth/reearth-flow/pull/2794)) [`e69332`](https://github.com/reearth/reearth-flow/commit/e69332)
- Update module github.com&#x2F;labstack&#x2F;echo&#x2F;v4 to v4.16.3 [security] ([#2793](https://github.com/reearth/reearth-flow/pull/2793)) [`d27ea9`](https://github.com/reearth/reearth-flow/commit/d27ea9)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;exporters&#x2F;otlp&#x2F;otlptrace&#x2F;otlptracegrpc to v1.45.0 [security] ([#2797](https://github.com/reearth/reearth-flow/pull/2797)) [`38feb6`](https://github.com/reearth/reearth-flow/commit/38feb6)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;exporters&#x2F;otlp&#x2F;otlptrace to v1.45.0 [security] ([#2796](https://github.com/reearth/reearth-flow/pull/2796)) [`63b163`](https://github.com/reearth/reearth-flow/commit/63b163)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;sdk to v1.47.0 [security] ([#2798](https://github.com/reearth/reearth-flow/pull/2798)) [`f23106`](https://github.com/reearth/reearth-flow/commit/f23106)
- Update module go.mongodb.org&#x2F;mongo-driver to v1.17.7 [security] ([#2791](https://github.com/reearth/reearth-flow/pull/2791)) [`f5106b`](https://github.com/reearth/reearth-flow/commit/f5106b)
- Update module github.com&#x2F;jackc&#x2F;pgx&#x2F;v5 to v5.9.2 [security] ([#2792](https://github.com/reearth/reearth-flow/pull/2792)) [`b59f1c`](https://github.com/reearth/reearth-flow/commit/b59f1c)
- Update module github.com&#x2F;go-jose&#x2F;go-jose&#x2F;v4 to v4.1.6 [security] ([#2789](https://github.com/reearth/reearth-flow/pull/2789)) [`59e341`](https://github.com/reearth/reearth-flow/commit/59e341)
- Update module github.com&#x2F;klauspost&#x2F;compress to v1.18.7 [security] ([#2790](https://github.com/reearth/reearth-flow/pull/2790)) [`759764`](https://github.com/reearth/reearth-flow/commit/759764)
- Update dependency golangci&#x2F;golangci-lint to v2.15.0 ([#2810](https://github.com/reearth/reearth-flow/pull/2810)) [`6feeb5`](https://github.com/reearth/reearth-flow/commit/6feeb5)
- Update actions&#x2F;create-github-app-token action to v3 ([#2814](https://github.com/reearth/reearth-flow/pull/2814)) [`6bb52f`](https://github.com/reearth/reearth-flow/commit/6bb52f)
- Update actions&#x2F;labeler action to v7 ([#2859](https://github.com/reearth/reearth-flow/pull/2859)) [`ac639c`](https://github.com/reearth/reearth-flow/commit/ac639c)
- Update module go.opentelemetry.io&#x2F;otel&#x2F;trace to v1.47.0 [security] ([#2799](https://github.com/reearth/reearth-flow/pull/2799)) [`8b7121`](https://github.com/reearth/reearth-flow/commit/8b7121)
- Update module golang.org&#x2F;x&#x2F;crypto to v0.52.0 [security] ([#2800](https://github.com/reearth/reearth-flow/pull/2800)) [`ecdac6`](https://github.com/reearth/reearth-flow/commit/ecdac6)
- Update module google.golang.org&#x2F;grpc to v1.83.2 [security] ([#2841](https://github.com/reearth/reearth-flow/pull/2841)) [`5ae203`](https://github.com/reearth/reearth-flow/commit/5ae203)
- Update module google.golang.org&#x2F;grpc to v1.83.1 [security] ([#2802](https://github.com/reearth/reearth-flow/pull/2802)) [`cbfbaa`](https://github.com/reearth/reearth-flow/commit/cbfbaa)
- Share Claude Code settings, skills and up-to-date agent docs ([#2822](https://github.com/reearth/reearth-flow/pull/2822)) [`4673be`](https://github.com/reearth/reearth-flow/commit/4673be)

#### 

- Update CODEOWNERS [`0d318a`](https://github.com/reearth/reearth-flow/commit/0d318a)

## 0.1.0-beta.1 - 2026-12-07

### Server

#### 🚀 Features

- Run view renders in the background and let a second request join them ([#2840](https://github.com/reearth/reearth-flow/pull/2840)) [`7aee12`](https://github.com/reearth/reearth-flow/commit/7aee12)
- Move node diagnostics to Postgres and remove Flow&[#39](https://github.com/reearth/reearth-flow/pull/39);s MongoDB code ([#2784](https://github.com/reearth/reearth-flow/pull/2784)) [`9b45b7`](https://github.com/reearth/reearth-flow/commit/9b45b7)

#### 🔧 Bug Fixes

- Send Content-Length on file downloads ([#2852](https://github.com/reearth/reearth-flow/pull/2852)) [`7bf139`](https://github.com/reearth/reearth-flow/commit/7bf139)
- Deliver every live log to job subscribers ([#2839](https://github.com/reearth/reearth-flow/pull/2839)) [`fc325e`](https://github.com/reearth/reearth-flow/commit/fc325e)
- Keep a job&[#39](https://github.com/reearth/reearth-flow/pull/39);s monitoring loop alive across resubscribes ([#2832](https://github.com/reearth/reearth-flow/pull/2832)) [`c11a98`](https://github.com/reearth/reearth-flow/commit/c11a98)

### Misc

#### Miscellaneous Tasks

- Update module google.golang.org&#x2F;grpc to v1.83.1 [security] ([#2802](https://github.com/reearth/reearth-flow/pull/2802)) [`cbfbaa`](https://github.com/reearth/reearth-flow/commit/cbfbaa)
- Share Claude Code settings, skills and up-to-date agent docs ([#2822](https://github.com/reearth/reearth-flow/pull/2822)) [`4673be`](https://github.com/reearth/reearth-flow/commit/4673be)

#### 

- Update CODEOWNERS [`0d318a`](https://github.com/reearth/reearth-flow/commit/0d318a)

### engine

#### ⚡️ Performance

- Upload rendered view files concurrently ([#2843](https://github.com/reearth/reearth-flow/pull/2843)) [`6e817b`](https://github.com/reearth/reearth-flow/commit/6e817b)

#### 🧪 Testing

- Restore the PLATEAU tests in CI ([#2848](https://github.com/reearth/reearth-flow/pull/2848)) [`8f0ca3`](https://github.com/reearth/reearth-flow/commit/8f0ca3)
- Skip tile output tests whose test data was removed ([#2845](https://github.com/reearth/reearth-flow/pull/2845)) [`8548b6`](https://github.com/reearth/reearth-flow/commit/8548b6)

### server, ui

#### 🚀 Features

- Measure opened debug runs against the workflow they ran ([#2847](https://github.com/reearth/reearth-flow/pull/2847)) [`f00122`](https://github.com/reearth/reearth-flow/commit/f00122)
- Count workflow variable changes as project edits ([#2833](https://github.com/reearth/reearth-flow/pull/2833)) [`249d5f`](https://github.com/reearth/reearth-flow/commit/249d5f)
- Switch between debug runs without losing your own ([#2842](https://github.com/reearth/reearth-flow/pull/2842)) [`30ab56`](https://github.com/reearth/reearth-flow/commit/30ab56)
- Add workspace pictures&#x2F;avatars to flow ([#2830](https://github.com/reearth/reearth-flow/pull/2830)) [`5108e8`](https://github.com/reearth/reearth-flow/commit/5108e8)

#### 🔧 Bug Fixes

- List each person&[#39](https://github.com/reearth/reearth-flow/pull/39);s latest debug run however old ([#2860](https://github.com/reearth/reearth-flow/pull/2860)) [`d2036c`](https://github.com/reearth/reearth-flow/commit/d2036c)
- List each person&[#39](https://github.com/reearth/reearth-flow/pull/39);s latest debug run under a playlist icon ([#2844](https://github.com/reearth/reearth-flow/pull/2844)) [`f2bd7c`](https://github.com/reearth/reearth-flow/commit/f2bd7c)

### ui

#### 🚀 Features

- Match the view map to the theme and use credited satellite imagery ([#2856](https://github.com/reearth/reearth-flow/pull/2856)) [`bff369`](https://github.com/reearth/reearth-flow/commit/bff369)
- Show render time only on slow view renders ([#2853](https://github.com/reearth/reearth-flow/pull/2853)) [`77041b`](https://github.com/reearth/reearth-flow/commit/77041b)

#### 🔧 Bug Fixes

- Fly Zoom to where the map draws a row ([#2849](https://github.com/reearth/reearth-flow/pull/2849)) [`58d4a5`](https://github.com/reearth/reearth-flow/commit/58d4a5)
- Keep each project&[#39](https://github.com/reearth/reearth-flow/pull/39);s debug run in its own IndexedDB record ([#2831](https://github.com/reearth/reearth-flow/pull/2831)) [`a68530`](https://github.com/reearth/reearth-flow/commit/a68530)

### 

#### Miscellaneous Tasks

- Update module google.golang.org&#x2F;grpc to v1.83.1 [security] ([#2802](https://github.com/reearth/reearth-flow/pull/2802)) [`cbfbaa`](https://github.com/reearth/reearth-flow/commit/cbfbaa)
- Share Claude Code settings, skills and up-to-date agent docs ([#2822](https://github.com/reearth/reearth-flow/pull/2822)) [`4673be`](https://github.com/reearth/reearth-flow/commit/4673be)

#### 

- Update CODEOWNERS [`0d318a`](https://github.com/reearth/reearth-flow/commit/0d318a)

## 0.1.0-alpha.39 - 2026-12-02

### Server

#### 🚀 Features

- Keep a debug run queued while the worker pool is full ([#2777](https://github.com/reearth/reearth-flow/pull/2777)) [`e1745a`](https://github.com/reearth/reearth-flow/commit/e1745a)

#### 🔧 Bug Fixes

- Log a room served with parked items once an hour, with a count of the loads in between ([#2785](https://github.com/reearth/reearth-flow/pull/2785)) [`a1a171`](https://github.com/reearth/reearth-flow/commit/a1a171)
- Heal a room copy that missed an edit, and republish one the relay lost ([#2774](https://github.com/reearth/reearth-flow/pull/2774)) [`656c5c`](https://github.com/reearth/reearth-flow/commit/656c5c)
- Finalize jobs through one idempotent reconcile ([#2753](https://github.com/reearth/reearth-flow/pull/2753)) [`5e3032`](https://github.com/reearth/reearth-flow/commit/5e3032)
- Stop the websocket relays losing updates ([#2773](https://github.com/reearth/reearth-flow/pull/2773)) [`17f063`](https://github.com/reearth/reearth-flow/commit/17f063)
- Treat Cloud Run&[#39](https://github.com/reearth/reearth-flow/pull/39);s front-end 500 as a busy pool ([#2781](https://github.com/reearth/reearth-flow/pull/2781)) [`2cecf7`](https://github.com/reearth/reearth-flow/commit/2cecf7)
- Treat Cloud Run&[#39](https://github.com/reearth/reearth-flow/pull/39);s 429 as a busy pool on every worker route ([#2776](https://github.com/reearth/reearth-flow/pull/2776)) [`c211ac`](https://github.com/reearth/reearth-flow/commit/c211ac)
- Never shrink a room&[#39](https://github.com/reearth/reearth-flow/pull/39);s checkpoint, and read it consistently ([#2759](https://github.com/reearth/reearth-flow/pull/2759)) [`8516b3`](https://github.com/reearth/reearth-flow/commit/8516b3)
- Align workspace RBAC with the roles and permissions matrix ([#2757](https://github.com/reearth/reearth-flow/pull/2757)) [`90c40b`](https://github.com/reearth/reearth-flow/commit/90c40b)
- Keep a room live when ygo re-creates it during teardown ([#2756](https://github.com/reearth/reearth-flow/pull/2756)) [`f44617`](https://github.com/reearth/reearth-flow/commit/f44617)
- Keep projects openable when a checkpoint holds parked items ([#2751](https://github.com/reearth/reearth-flow/pull/2751)) [`c61e1c`](https://github.com/reearth/reearth-flow/commit/c61e1c)

#### Miscellaneous Tasks

- Remove the unused attachOpMiddleware ([#2766](https://github.com/reearth/reearth-flow/pull/2766)) [`9d82cc`](https://github.com/reearth/reearth-flow/commit/9d82cc)
- Update reearthx ([#2779](https://github.com/reearth/reearth-flow/pull/2779)) [`d0e19b`](https://github.com/reearth/reearth-flow/commit/d0e19b)

### Misc

#### 🚀 Features

- Pointcloud type revision and parsing ([#2748](https://github.com/reearth/reearth-flow/pull/2748)) [`296825`](https://github.com/reearth/reearth-flow/commit/296825)

### api

#### Miscellaneous Tasks

- Bump andybalholm&#x2F;brotli to v1.2.7 for CVE-2026-111497 ([#2819](https://github.com/reearth/reearth-flow/pull/2819)) [`a7cfc7`](https://github.com/reearth/reearth-flow/commit/a7cfc7)

### ci

#### Miscellaneous Tasks

- Keep a separate Rust cache per engine CI job ([#2758](https://github.com/reearth/reearth-flow/pull/2758)) [`2c1027`](https://github.com/reearth/reearth-flow/commit/2c1027)

### engine

#### 🚀 Features

- Publish a log as soon as the worker starts a job ([#2778](https://github.com/reearth/reearth-flow/pull/2778)) [`38b2ef`](https://github.com/reearth/reearth-flow/commit/38b2ef)
- PLATEAU6 flatten attribute with generalized query language ([#2755](https://github.com/reearth/reearth-flow/pull/2755)) [`502d40`](https://github.com/reearth/reearth-flow/commit/502d40)
- Check plateau6 T03 xlink targets against the XSDs ([#2754](https://github.com/reearth/reearth-flow/pull/2754)) [`671c20`](https://github.com/reearth/reearth-flow/commit/671c20)

#### 🔧 Bug Fixes

- Revert [#2815](https://github.com/reearth/reearth-flow/pull/2815) (GCS multipart put) ([#2826](https://github.com/reearth/reearth-flow/pull/2826)) [`93824a`](https://github.com/reearth/reearth-flow/commit/93824a)
- Leave a failed report saying why when a view render fails ([#2823](https://github.com/reearth/reearth-flow/pull/2823)) [`8ca8a3`](https://github.com/reearth/reearth-flow/commit/8ca8a3)
- Chunked GCS put ([#2815](https://github.com/reearth/reearth-flow/pull/2815)) [`fe5c4a`](https://github.com/reearth/reearth-flow/commit/fe5c4a)
- Run Attribute Aggregator on a single thread to keep feature order ([#2820](https://github.com/reearth/reearth-flow/pull/2820)) [`d7b715`](https://github.com/reearth/reearth-flow/commit/d7b715)
- Leave nothing behind when a &#x2F;run request is dropped ([#2775](https://github.com/reearth/reearth-flow/pull/2775)) [`4d794a`](https://github.com/reearth/reearth-flow/commit/4d794a)
- Plateau6 test tileset.json using generate-truth ([#2752](https://github.com/reearth/reearth-flow/pull/2752)) [`6cce15`](https://github.com/reearth/reearth-flow/commit/6cce15)

#### ✨ Refactor

- Give XML Fragmenter a source property instead of a root oneOf ([#2783](https://github.com/reearth/reearth-flow/pull/2783)) [`3a9050`](https://github.com/reearth/reearth-flow/commit/3a9050)

### engine, server

#### 🚀 Features

- Audit and expose the CZML Reader and Writer ([#2735](https://github.com/reearth/reearth-flow/pull/2735)) [`26d9d5`](https://github.com/reearth/reearth-flow/commit/26d9d5)

#### 🔧 Bug Fixes

- Translate palette actions into Japanese and fail CI on English ([#2782](https://github.com/reearth/reearth-flow/pull/2782)) [`0d8ddd`](https://github.com/reearth/reearth-flow/commit/0d8ddd)

### server, ui

#### 🔧 Bug Fixes

- Refuse recovery entries the store cannot rebuild, and fence a partway rollback ([#2771](https://github.com/reearth/reearth-flow/pull/2771)) [`13af82`](https://github.com/reearth/reearth-flow/commit/13af82)
- Add per user render restriction ([#2750](https://github.com/reearth/reearth-flow/pull/2750)) [`b8c754`](https://github.com/reearth/reearth-flow/commit/b8c754)

### ui

#### 🔧 Bug Fixes

- Various Small UI Fixes ([#2818](https://github.com/reearth/reearth-flow/pull/2818)) [`7fe864`](https://github.com/reearth/reearth-flow/commit/7fe864)
- Give project and workflow imports a clear importing state ([#2787](https://github.com/reearth/reearth-flow/pull/2787)) [`346fef`](https://github.com/reearth/reearth-flow/commit/346fef)
- Parse workflow variables successfully to schema preview ([#2765](https://github.com/reearth/reearth-flow/pull/2765)) [`400976`](https://github.com/reearth/reearth-flow/commit/400976)
- Gate actions by the roles and permissions matrix ([#2764](https://github.com/reearth/reearth-flow/pull/2764)) [`6ca400`](https://github.com/reearth/reearth-flow/commit/6ca400)

#### Miscellaneous Tasks

- December dependency updates [FLOW-DEV-313] ([#2816](https://github.com/reearth/reearth-flow/pull/2816)) [`d6eadc`](https://github.com/reearth/reearth-flow/commit/d6eadc)
- Update japanese translation for FLOW early access ([#2786](https://github.com/reearth/reearth-flow/pull/2786)) [`9d9556`](https://github.com/reearth/reearth-flow/commit/9d9556)
- Add confirmation&#x2F;warning dialog when closing action param without saving ([#2769](https://github.com/reearth/reearth-flow/pull/2769)) [`d737f9`](https://github.com/reearth/reearth-flow/commit/d737f9)
- Add early access disclaimer ([#2767](https://github.com/reearth/reearth-flow/pull/2767)) [`f326c6`](https://github.com/reearth/reearth-flow/commit/f326c6)
- Add feedback url and clean up icons ([#2760](https://github.com/reearth/reearth-flow/pull/2760)) [`5d04f7`](https://github.com/reearth/reearth-flow/commit/5d04f7)

### ui, server

#### 🚀 Features

- Embed route for dashboard ([#2780](https://github.com/reearth/reearth-flow/pull/2780)) [`28a95f`](https://github.com/reearth/reearth-flow/commit/28a95f)

### 

#### 🚀 Features

- Pointcloud type revision and parsing ([#2748](https://github.com/reearth/reearth-flow/pull/2748)) [`296825`](https://github.com/reearth/reearth-flow/commit/296825)

## 0.1.0-alpha.38 - 2026-11-24

### Server

#### 🚀 Features

- Accept workspace_ids in internal ListProjects ([#2747](https://github.com/reearth/reearth-flow/pull/2747)) [`04a2fb`](https://github.com/reearth/reearth-flow/commit/04a2fb)
- Search projects across a list of workspaces ([#2736](https://github.com/reearth/reearth-flow/pull/2736)) [`d702c4`](https://github.com/reearth/reearth-flow/commit/d702c4)
- Add a Postgres backend for job live data (logs, diagnostics, job-complete) ([#2653](https://github.com/reearth/reearth-flow/pull/2653)) [`c5d063`](https://github.com/reearth/reearth-flow/commit/c5d063)
- Save workflow versions on save, run and deploy, and stamp projects from them ([#2720](https://github.com/reearth/reearth-flow/pull/2720)) [`32dfe9`](https://github.com/reearth/reearth-flow/commit/32dfe9)
- Take write access from open sessions when a project is locked ([#2700](https://github.com/reearth/reearth-flow/pull/2700)) [`f6e32c`](https://github.com/reearth/reearth-flow/commit/f6e32c)
- Enforce project lock on the workflow document ([#2699](https://github.com/reearth/reearth-flow/pull/2699)) [`995b1b`](https://github.com/reearth/reearth-flow/commit/995b1b)

#### 🔧 Bug Fixes

- Bump otel and gorilla&#x2F;websocket to clear govulncheck in websocket-go ([#2749](https://github.com/reearth/reearth-flow/pull/2749)) [`a11ddc`](https://github.com/reearth/reearth-flow/commit/a11ddc)
- Keep the newer project lock when two instances change it at once ([#2733](https://github.com/reearth/reearth-flow/pull/2733)) [`4d268d`](https://github.com/reearth/reearth-flow/commit/4d268d)

#### Miscellaneous Tasks

- Bump ygo to v1.57.1 in websocket-go ([#2732](https://github.com/reearth/reearth-flow/pull/2732)) [`3558c8`](https://github.com/reearth/reearth-flow/commit/3558c8)

### Misc

#### 🚀 Features

- Add mesh merger ([#2731](https://github.com/reearth/reearth-flow/pull/2731)) [`56523e`](https://github.com/reearth/reearth-flow/commit/56523e)

#### 🔧 Bug Fixes

- No retriangulation in fld ([#2740](https://github.com/reearth/reearth-flow/pull/2740)) [`e63f98`](https://github.com/reearth/reearth-flow/commit/e63f98)
- Tell the user whether saving created a new version ([#2726](https://github.com/reearth/reearth-flow/pull/2726)) [`0046cf`](https://github.com/reearth/reearth-flow/commit/0046cf)
- Limiting scope for texture cache and increasing the decoded raster size limit ([#2717](https://github.com/reearth/reearth-flow/pull/2717)) [`2b2c07`](https://github.com/reearth/reearth-flow/commit/2b2c07)
- Support bad repeat uv ([#2715](https://github.com/reearth/reearth-flow/pull/2715)) [`b0b448`](https://github.com/reearth/reearth-flow/commit/b0b448)
- Opaque atlas background ([#2714](https://github.com/reearth/reearth-flow/pull/2714)) [`07ddfe`](https://github.com/reearth/reearth-flow/commit/07ddfe)
- Cli and worker respects num-threads argument ([#2712](https://github.com/reearth/reearth-flow/pull/2712)) [`2a4e3f`](https://github.com/reearth/reearth-flow/commit/2a4e3f)
- Stop flushing each time in decompressor ([#2711](https://github.com/reearth/reearth-flow/pull/2711)) [`b03503`](https://github.com/reearth/reearth-flow/commit/b03503)

### engine

#### 🚀 Features

- Build local CityGML Writer zip archives in place ([#2696](https://github.com/reearth/reearth-flow/pull/2696)) [`cfd48f`](https://github.com/reearth/reearth-flow/commit/cfd48f)
- Check plateau6 LOD1 planarity at 0.001m and LOD2-3 at 0.03m ([#2710](https://github.com/reearth/reearth-flow/pull/2710)) [`9f8c1f`](https://github.com/reearth/reearth-flow/commit/9f8c1f)
- Check plateau6 L10 orientation per polygon boundary ([#2704](https://github.com/reearth/reearth-flow/pull/2704)) [`33aa75`](https://github.com/reearth/reearth-flow/commit/33aa75)
- Read CityGML Writer ADE schemas over https instead of built-in i-UR ([#2694](https://github.com/reearth/reearth-flow/pull/2694)) [`ee1ee6`](https://github.com/reearth/reearth-flow/commit/ee1ee6)
- Implement XAL Address processing in PLATEAU6 ([#2686](https://github.com/reearth/reearth-flow/pull/2686)) [`388507`](https://github.com/reearth/reearth-flow/commit/388507)

#### 🔧 Bug Fixes

- PLATEAU6 attribute order preservation ([#2718](https://github.com/reearth/reearth-flow/pull/2718)) [`884a3e`](https://github.com/reearth/reearth-flow/commit/884a3e)

#### 📖 Documentation

- State the modification and license of PLATEAU test data ([#2729](https://github.com/reearth/reearth-flow/pull/2729)) [`36b72f`](https://github.com/reearth/reearth-flow/commit/36b72f)

#### ✨ Refactor

- Split DomainOfDefinitionValidator and fix cross-file xlinks ([#2739](https://github.com/reearth/reearth-flow/pull/2739)) [`836a8b`](https://github.com/reearth/reearth-flow/commit/836a8b)

#### Miscellaneous Tasks

- Migrate to Rust edition 2024 ([#2693](https://github.com/reearth/reearth-flow/pull/2693)) [`81a826`](https://github.com/reearth/reearth-flow/commit/81a826)

### ui

#### 🚀 Features

- Show every feature in the data preview table ([#2741](https://github.com/reearth/reearth-flow/pull/2741)) [`58d80d`](https://github.com/reearth/reearth-flow/commit/58d80d)
- Add run to selected action ([#2721](https://github.com/reearth/reearth-flow/pull/2721)) [`f2fa86`](https://github.com/reearth/reearth-flow/commit/f2fa86)
- Add FLOW early access disclaimer and banner ([#2725](https://github.com/reearth/reearth-flow/pull/2725)) [`5e83fb`](https://github.com/reearth/reearth-flow/commit/5e83fb)
- Add cms asset selection ([#2719](https://github.com/reearth/reearth-flow/pull/2719)) [`2310f7`](https://github.com/reearth/reearth-flow/commit/2310f7)
- Read the project lock from the project, not the shared document ([#2701](https://github.com/reearth/reearth-flow/pull/2701)) [`2d4d3b`](https://github.com/reearth/reearth-flow/commit/2d4d3b)
- Let users name output ZIP downloads ([#2697](https://github.com/reearth/reearth-flow/pull/2697)) [`971dcc`](https://github.com/reearth/reearth-flow/commit/971dcc)

#### 🔧 Bug Fixes

- Repair e2e assertions broken by recent UI changes ([#2737](https://github.com/reearth/reearth-flow/pull/2737)) [`fab0d5`](https://github.com/reearth/reearth-flow/commit/fab0d5)
- Prevent download logs until job has finished and fix filtering ([#2742](https://github.com/reearth/reearth-flow/pull/2742)) [`1554f1`](https://github.com/reearth/reearth-flow/commit/1554f1)
- Refetch versions each time the version dialog opens ([#2723](https://github.com/reearth/reearth-flow/pull/2723)) [`503e91`](https://github.com/reearth/reearth-flow/commit/503e91)
- Stop writing to the workflow document without a user action ([#2722](https://github.com/reearth/reearth-flow/pull/2722)) [`33f6a6`](https://github.com/reearth/reearth-flow/commit/33f6a6)
- Revert the trigger toggle when enabling is refused ([#2713](https://github.com/reearth/reearth-flow/pull/2713)) [`bd8ac0`](https://github.com/reearth/reearth-flow/commit/bd8ac0)
- Stop mirroring the sharing token into the Yjs doc ([#2707](https://github.com/reearth/reearth-flow/pull/2707)) [`8a62ab`](https://github.com/reearth/reearth-flow/commit/8a62ab)
- Stop rewriting the project lock on every project open ([#2706](https://github.com/reearth/reearth-flow/pull/2706)) [`002f07`](https://github.com/reearth/reearth-flow/commit/002f07)
- Stop writing to the Yjs doc when nothing changed ([#2698](https://github.com/reearth/reearth-flow/pull/2698)) [`79db48`](https://github.com/reearth/reearth-flow/commit/79db48)

#### Miscellaneous Tasks

- Move the nginx base image to 1.31 (CVE-2026-123007) ([#2734](https://github.com/reearth/reearth-flow/pull/2734)) [`322a7f`](https://github.com/reearth/reearth-flow/commit/322a7f)
- Update papers, buildings and terrain icons ([#2702](https://github.com/reearth/reearth-flow/pull/2702)) [`1f2d5f`](https://github.com/reearth/reearth-flow/commit/1f2d5f)

### ui, server

#### 🚀 Features

- Show contributors on each version in the version history ([#2727](https://github.com/reearth/reearth-flow/pull/2727)) [`fc9250`](https://github.com/reearth/reearth-flow/commit/fc9250)

### websocket

#### 🚀 Features

- Save workflow versions from user edits ([#2716](https://github.com/reearth/reearth-flow/pull/2716)) [`4dc0f8`](https://github.com/reearth/reearth-flow/commit/4dc0f8)

### 

#### 🚀 Features

- Add mesh merger ([#2731](https://github.com/reearth/reearth-flow/pull/2731)) [`56523e`](https://github.com/reearth/reearth-flow/commit/56523e)

#### 🔧 Bug Fixes

- No retriangulation in fld ([#2740](https://github.com/reearth/reearth-flow/pull/2740)) [`e63f98`](https://github.com/reearth/reearth-flow/commit/e63f98)
- Tell the user whether saving created a new version ([#2726](https://github.com/reearth/reearth-flow/pull/2726)) [`0046cf`](https://github.com/reearth/reearth-flow/commit/0046cf)
- Limiting scope for texture cache and increasing the decoded raster size limit ([#2717](https://github.com/reearth/reearth-flow/pull/2717)) [`2b2c07`](https://github.com/reearth/reearth-flow/commit/2b2c07)
- Support bad repeat uv ([#2715](https://github.com/reearth/reearth-flow/pull/2715)) [`b0b448`](https://github.com/reearth/reearth-flow/commit/b0b448)
- Opaque atlas background ([#2714](https://github.com/reearth/reearth-flow/pull/2714)) [`07ddfe`](https://github.com/reearth/reearth-flow/commit/07ddfe)
- Cli and worker respects num-threads argument ([#2712](https://github.com/reearth/reearth-flow/pull/2712)) [`2a4e3f`](https://github.com/reearth/reearth-flow/commit/2a4e3f)
- Stop flushing each time in decompressor ([#2711](https://github.com/reearth/reearth-flow/pull/2711)) [`b03503`](https://github.com/reearth/reearth-flow/commit/b03503)

## 0.1.0-alpha.37 - 2026-11-16

### Server

#### 🚀 Features

- Record who ran a job and expose project authorship to the internal API ([#2691](https://github.com/reearth/reearth-flow/pull/2691)) [`79ec99`](https://github.com/reearth/reearth-flow/commit/79ec99)
- Add CMS triggers run over the internal API ([#2679](https://github.com/reearth/reearth-flow/pull/2679)) [`09c0a9`](https://github.com/reearth/reearth-flow/commit/09c0a9)
- Enforce the new Flow plan limits ([#2660](https://github.com/reearth/reearth-flow/pull/2660)) [`51d24e`](https://github.com/reearth/reearth-flow/commit/51d24e)

#### 🔧 Bug Fixes

- Read job logs from per-job redis streams instead of SCAN ([#2634](https://github.com/reearth/reearth-flow/pull/2634)) [`aafa4e`](https://github.com/reearth/reearth-flow/commit/aafa4e)
- Read back jobs whose run parameters have no project ([#2672](https://github.com/reearth/reearth-flow/pull/2672)) [`845397`](https://github.com/reearth/reearth-flow/commit/845397)
- Authenticate scheduled trigger runs with Cloud Scheduler OIDC ([#2668](https://github.com/reearth/reearth-flow/pull/2668)) [`347725`](https://github.com/reearth/reearth-flow/commit/347725)
- Retry refused scheduled trigger runs and show why a run did not start ([#2662](https://github.com/reearth/reearth-flow/pull/2662)) [`5c7681`](https://github.com/reearth/reearth-flow/commit/5c7681)

### api, ui

#### 🚀 Features

- Send error codes for view errors and say when no worker is free ([#2670](https://github.com/reearth/reearth-flow/pull/2670)) [`6ee3f4`](https://github.com/reearth/reearth-flow/commit/6ee3f4)

### engine

#### 🚀 Features

- CityGML Writer zip output and per-feature output paths ([#2684](https://github.com/reearth/reearth-flow/pull/2684)) [`ec6624`](https://github.com/reearth/reearth-flow/commit/ec6624)
- Align plateau6 L07–L09 and L13 with the new quality spec ([#2680](https://github.com/reearth/reearth-flow/pull/2680)) [`f4f03d`](https://github.com/reearth/reearth-flow/commit/f4f03d)
- Unify CityGML XML attribute representation ([#2671](https://github.com/reearth/reearth-flow/pull/2671)) [`85cade`](https://github.com/reearth/reearth-flow/commit/85cade)
- CityGML leaf attributes fix ([#2661](https://github.com/reearth/reearth-flow/pull/2661)) [`7633fa`](https://github.com/reearth/reearth-flow/commit/7633fa)
- Implement the plateau6 L07 spec change ([#2677](https://github.com/reearth/reearth-flow/pull/2677)) [`ae8179`](https://github.com/reearth/reearth-flow/commit/ae8179)
- Write CityGML terrain as a valid dem:TINRelief ([#2628](https://github.com/reearth/reearth-flow/pull/2628)) [`38b7eb`](https://github.com/reearth/reearth-flow/commit/38b7eb)
- Check plateau6 L03 attributes and association roles against the objectlist ([#2669](https://github.com/reearth/reearth-flow/pull/2669)) [`545c5b`](https://github.com/reearth/reearth-flow/commit/545c5b)

#### 🔧 Bug Fixes

- Handle NaN coordinates in the L06 extents check ([#2689](https://github.com/reearth/reearth-flow/pull/2689)) [`5a3104`](https://github.com/reearth/reearth-flow/commit/5a3104)
- Write relative codeSpace as-is and any valid hoisted attribute in the CityGML Writer ([#2685](https://github.com/reearth/reearth-flow/pull/2685)) [`d0e136`](https://github.com/reearth/reearth-flow/commit/d0e136)

#### 🧪 Testing

- Keep workflow-tests outputs in data&#x2F;results&#x2F;quality-check ([#2673](https://github.com/reearth/reearth-flow/pull/2673)) [`26322f`](https://github.com/reearth/reearth-flow/commit/26322f)

### ui

#### 🚀 Features

- Show who ran a job in the jobs list and job details ([#2692](https://github.com/reearth/reearth-flow/pull/2692)) [`ebf484`](https://github.com/reearth/reearth-flow/commit/ebf484)
- Add new restriction policies ([#2674](https://github.com/reearth/reearth-flow/pull/2674)) [`09081a`](https://github.com/reearth/reearth-flow/commit/09081a)
- Show a debug run summary and require unique workflow variable names ([#2675](https://github.com/reearth/reearth-flow/pull/2675)) [`53d163`](https://github.com/reearth/reearth-flow/commit/53d163)

#### 🔧 Bug Fixes

- Stop the project lifecycle e2e from leaking projects ([#2681](https://github.com/reearth/reearth-flow/pull/2681)) [`c850c3`](https://github.com/reearth/reearth-flow/commit/c850c3)
- Remove dead Value Editor and fix FlowExpr editor insertions ([#2688](https://github.com/reearth/reearth-flow/pull/2688)) [`0d3b9a`](https://github.com/reearth/reearth-flow/commit/0d3b9a)
- Debug run staleness, finished-run logs, and status tooltip ([#2682](https://github.com/reearth/reearth-flow/pull/2682)) [`1e88ba`](https://github.com/reearth/reearth-flow/commit/1e88ba)

#### Miscellaneous Tasks

- Vite package update ([#2678](https://github.com/reearth/reearth-flow/pull/2678)) [`9100e8`](https://github.com/reearth/reearth-flow/commit/9100e8)

### ui, server

#### 🚀 Features

- Show user profile pictures ([#2695](https://github.com/reearth/reearth-flow/pull/2695)) [`3142f6`](https://github.com/reearth/reearth-flow/commit/3142f6)

#### 🔧 Bug Fixes

- Keep workflow variable values and names intact from save to run ([#2690](https://github.com/reearth/reearth-flow/pull/2690)) [`c855bc`](https://github.com/reearth/reearth-flow/commit/c855bc)
- Deployment, job and trigger error handling and display ([#2683](https://github.com/reearth/reearth-flow/pull/2683)) [`bbfca6`](https://github.com/reearth/reearth-flow/commit/bbfca6)

## 0.1.0-alpha.36 - 2026-11-09

### Server

#### 🚀 Features

- Expose every layer of an intermediate-data view ([#2657](https://github.com/reearth/reearth-flow/pull/2657)) [`e0961a`](https://github.com/reearth/reearth-flow/commit/e0961a)
- Accept run-time variables on deployment runs and record job variables [FLOW-DEV-309] ([#2643](https://github.com/reearth/reearth-flow/pull/2643)) [`062d23`](https://github.com/reearth/reearth-flow/commit/062d23)
- Add unit test rule ([#2612](https://github.com/reearth/reearth-flow/pull/2612)) [`af1918`](https://github.com/reearth/reearth-flow/commit/af1918)
- Save workflow variables on deployments and enforce required [FLOW-DEV-303] ([#2625](https://github.com/reearth/reearth-flow/pull/2625)) [`178ec0`](https://github.com/reearth/reearth-flow/commit/178ec0)
- Add createdBy and updatedBy to projects [FLOW-DEV-302] ([#2620](https://github.com/reearth/reearth-flow/pull/2620)) [`b232f8`](https://github.com/reearth/reearth-flow/commit/b232f8)
- Label Batch jobs with workspace and log job events for usage analytics ([#2610](https://github.com/reearth/reearth-flow/pull/2610)) [`8e33ee`](https://github.com/reearth/reearth-flow/commit/8e33ee)

#### 🔧 Bug Fixes

- Accept number, choice and date trigger variables [FLOW-DEV-306] ([#2630](https://github.com/reearth/reearth-flow/pull/2630)) [`e1eb60`](https://github.com/reearth/reearth-flow/commit/e1eb60)

#### Miscellaneous Tasks

- Bump reearth-accounts to tolerate hidden user emails ([#2666](https://github.com/reearth/reearth-flow/pull/2666)) [`6825b3`](https://github.com/reearth/reearth-flow/commit/6825b3)
- Remove the legacy Rust websocket server ([#2647](https://github.com/reearth/reearth-flow/pull/2647)) [`c84903`](https://github.com/reearth/reearth-flow/commit/c84903)

### Misc

#### Miscellaneous Tasks

- License project under Apache-2.0 only ([#2646](https://github.com/reearth/reearth-flow/pull/2646)) [`aad5f3`](https://github.com/reearth/reearth-flow/commit/aad5f3)

### ci

#### Miscellaneous Tasks

- Pass explicit secrets to reusable workflows instead of inherit ([#2651](https://github.com/reearth/reearth-flow/pull/2651)) [`5d57a0`](https://github.com/reearth/reearth-flow/commit/5d57a0)

### engine

#### 🚀 Features

- PLATEAU6 data-convert 03-frn-veg vegetation part ([#2658](https://github.com/reearth/reearth-flow/pull/2658)) [`078956`](https://github.com/reearth/reearth-flow/commit/078956)
- Build the i-UR schemas into the CityGML Writer ([#2637](https://github.com/reearth/reearth-flow/pull/2637)) [`63722f`](https://github.com/reearth/reearth-flow/commit/63722f)
- Render a mixed 2D&#x2F;3D port&[#39](https://github.com/reearth/reearth-flow/pull/39);s view as 3D Tiles and vector tiles ([#2654](https://github.com/reearth/reearth-flow/pull/2654)) [`762a2e`](https://github.com/reearth/reearth-flow/commit/762a2e)
- Initialize PLATEAU6 data-convert 06-area-urf workflow ([#2645](https://github.com/reearth/reearth-flow/pull/2645)) [`ee3883`](https://github.com/reearth/reearth-flow/commit/ee3883)
- Add the plateau6 flood risk data conversion ([#2644](https://github.com/reearth/reearth-flow/pull/2644)) [`d8f0ca`](https://github.com/reearth/reearth-flow/commit/d8f0ca)
- Nest i-UR ADE objects in the wrapper the source used ([#2624](https://github.com/reearth/reearth-flow/pull/2624)) [`b2ffac`](https://github.com/reearth/reearth-flow/commit/b2ffac)
- Write repeated CityGML geometry once and reference it ([#2621](https://github.com/reearth/reearth-flow/pull/2621)) [`21d178`](https://github.com/reearth/reearth-flow/commit/21d178)
- Write nested CityGML objects under their parents instead of flattening them ([#2605](https://github.com/reearth/reearth-flow/pull/2605)) [`da1fd4`](https://github.com/reearth/reearth-flow/commit/da1fd4)
- Initialize PLATEAU6 04-luse-lsld workflow ([#2602](https://github.com/reearth/reearth-flow/pull/2602)) [`c061f9`](https://github.com/reearth/reearth-flow/commit/c061f9)
- Report unreadable geometry in plateau6 quality checks ([#2631](https://github.com/reearth/reearth-flow/pull/2631)) [`90dd19`](https://github.com/reearth/reearth-flow/commit/90dd19)
- Port MVT writer geometric error driven simplification to main ([#2622](https://github.com/reearth/reearth-flow/pull/2622)) [`1b5ff6`](https://github.com/reearth/reearth-flow/commit/1b5ff6)
- Add the plateau6 unf quality check ([#2603](https://github.com/reearth/reearth-flow/pull/2603)) [`908d4a`](https://github.com/reearth/reearth-flow/commit/908d4a)
- Add the plateau6 gen quality check ([#2626](https://github.com/reearth/reearth-flow/pull/2626)) [`e66a49`](https://github.com/reearth/reearth-flow/commit/e66a49)
- Add a generic JP Mesh Code Extractor ([#2562](https://github.com/reearth/reearth-flow/pull/2562)) [`a75ce2`](https://github.com/reearth/reearth-flow/commit/a75ce2)

#### 🔧 Bug Fixes

- Port PLATEAU6 data-convert workflows to i-UR 4.0.2 and minor fixes ([#2639](https://github.com/reearth/reearth-flow/pull/2639)) [`b09fc8`](https://github.com/reearth/reearth-flow/commit/b09fc8)

#### ✨ Refactor

- Audit Extruder and expose it in the base palette ([#2577](https://github.com/reearth/reearth-flow/pull/2577)) [`091b1f`](https://github.com/reearth/reearth-flow/commit/091b1f)

#### Miscellaneous Tasks

- Upgrade shared schemas to i-UR 4.0.2 and bump fastxml ([#2665](https://github.com/reearth/reearth-flow/pull/2665)) [`c54e4d`](https://github.com/reearth/reearth-flow/commit/c54e4d)

### engine,server

#### 🚀 Features

- Audit the CityGML Writer and add it to the palette ([#2641](https://github.com/reearth/reearth-flow/pull/2641)) [`b8f545`](https://github.com/reearth/reearth-flow/commit/b8f545)

### engine,ui

#### 🚀 Features

- Add uuid module to FlowExpr ([#2633](https://github.com/reearth/reearth-flow/pull/2633)) [`b6ea72`](https://github.com/reearth/reearth-flow/commit/b6ea72)

### ui

#### 🚀 Features

- Draw a mixed 2D&#x2F;3D port&[#39](https://github.com/reearth/reearth-flow/pull/39);s view as two layers on one map ([#2659](https://github.com/reearth/reearth-flow/pull/2659)) [`90336f`](https://github.com/reearth/reearth-flow/commit/90336f)
- Allow for workflow variables on deployments and variables to deployment, jobs and trigger details [FLOW-DEV-310] ([#2652](https://github.com/reearth/reearth-flow/pull/2652)) [`07928c`](https://github.com/reearth/reearth-flow/commit/07928c)
- Add createdBy and updatedBy to Project Filtering and Information to project card [FLOW-DEV-304] ([#2629](https://github.com/reearth/reearth-flow/pull/2629)) [`6f990d`](https://github.com/reearth/reearth-flow/commit/6f990d)

#### 🔧 Bug Fixes

- Improve trigger variables and types to match project params [FLOW-DEV-305] ([#2632](https://github.com/reearth/reearth-flow/pull/2632)) [`1262fc`](https://github.com/reearth/reearth-flow/commit/1262fc)

#### Miscellaneous Tasks

- Update github workflow ([#2667](https://github.com/reearth/reearth-flow/pull/2667)) [`ee711f`](https://github.com/reearth/reearth-flow/commit/ee711f)
- November 2026 dependency updates ([#2649](https://github.com/reearth/reearth-flow/pull/2649)) [`97e245`](https://github.com/reearth/reearth-flow/commit/97e245)

### ui, server

#### 🚀 Features

- Generate, hash and show API trigger tokens once ([#2656](https://github.com/reearth/reearth-flow/pull/2656)) [`73e10d`](https://github.com/reearth/reearth-flow/commit/73e10d)
- Add shared project protection, required vars enforcement (debug runs) and prevent trigger spam [FLOW-DEV-307] ([#2638](https://github.com/reearth/reearth-flow/pull/2638)) [`311638`](https://github.com/reearth/reearth-flow/commit/311638)

#### 🔧 Bug Fixes

- Send owning workspace with CMS project lookups [FLOW-DEV-308] ([#2642](https://github.com/reearth/reearth-flow/pull/2642)) [`521067`](https://github.com/reearth/reearth-flow/commit/521067)

### websocket-go

#### 🔧 Bug Fixes

- Bump andybalholm&#x2F;brotli to v1.2.7 for GO-2026-6888 ([#2663](https://github.com/reearth/reearth-flow/pull/2663)) [`7759ab`](https://github.com/reearth/reearth-flow/commit/7759ab)
- Stop TestWakeRoomBroadcastsToEveryRoom racing the room reader ([#2655](https://github.com/reearth/reearth-flow/pull/2655)) [`2209ba`](https://github.com/reearth/reearth-flow/commit/2209ba)
- Trim the per-room Redis stream and page catch-up ([#2567](https://github.com/reearth/reearth-flow/pull/2567)) [`10f6c2`](https://github.com/reearth/reearth-flow/commit/10f6c2)
- Stop concurrent appends from overwriting a Yjs update ([#2566](https://github.com/reearth/reearth-flow/pull/2566)) [`ab4d9a`](https://github.com/reearth/reearth-flow/commit/ab4d9a)

### 

#### Miscellaneous Tasks

- License project under Apache-2.0 only ([#2646](https://github.com/reearth/reearth-flow/pull/2646)) [`aad5f3`](https://github.com/reearth/reearth-flow/commit/aad5f3)

## 0.1.0-alpha.35 - 2026-10-27

### Server

#### 🚀 Features

- Take Flow run limits from the workspace&[#39](https://github.com/reearth/reearth-flow/pull/39);s plan ([#2597](https://github.com/reearth/reearth-flow/pull/2597)) [`7f5596`](https://github.com/reearth/reearth-flow/commit/7f5596)
- Apply postgres migration on deploy ([#2591](https://github.com/reearth/reearth-flow/pull/2591)) [`535dfd`](https://github.com/reearth/reearth-flow/commit/535dfd)
- Add the gRPC internal API for reearth-dashboard ([#2573](https://github.com/reearth/reearth-flow/pull/2573)) [`651e4f`](https://github.com/reearth/reearth-flow/commit/651e4f)
- Add project alias, visibility, metadata and stars ([#2565](https://github.com/reearth/reearth-flow/pull/2565)) [`6c263b`](https://github.com/reearth/reearth-flow/commit/6c263b)

#### 🔧 Bug Fixes

- Gql body buffering ([#2600](https://github.com/reearth/reearth-flow/pull/2600)) [`a8247a`](https://github.com/reearth/reearth-flow/commit/a8247a)
- Use explicit columns for project list&#x2F;search queries ([#2583](https://github.com/reearth/reearth-flow/pull/2583)) [`02ccd2`](https://github.com/reearth/reearth-flow/commit/02ccd2)

### Misc

#### Miscellaneous Tasks

- Bump Rust toolchain to 1.99.1 ([#2607](https://github.com/reearth/reearth-flow/pull/2607)) [`8f9721`](https://github.com/reearth/reearth-flow/commit/8f9721)

### api, ui

#### 🔧 Bug Fixes

- Check project access when authorizing websocket connections ([#2569](https://github.com/reearth/reearth-flow/pull/2569)) [`0b19a1`](https://github.com/reearth/reearth-flow/commit/0b19a1)

### engine

#### 🚀 Features

- Write feature attributes, generic attributes and codelists from the CityGML Writer ([#2542](https://github.com/reearth/reearth-flow/pull/2542)) [`2290ba`](https://github.com/reearth/reearth-flow/commit/2290ba)
- Add the plateau6 wtr quality check ([#2595](https://github.com/reearth/reearth-flow/pull/2595)) [`3f21ff`](https://github.com/reearth/reearth-flow/commit/3f21ff)
- Read CityGML content rules from the XSDs at runtime ([#2511](https://github.com/reearth/reearth-flow/pull/2511)) [`ac14c5`](https://github.com/reearth/reearth-flow/commit/ac14c5)
- Read the CityGML 3.0 objectlist format for plateau6 quality checks ([#2578](https://github.com/reearth/reearth-flow/pull/2578)) [`974fed`](https://github.com/reearth/reearth-flow/commit/974fed)
- Draco decoding support ([#2581](https://github.com/reearth/reearth-flow/pull/2581)) [`3ae3b0`](https://github.com/reearth/reearth-flow/commit/3ae3b0)
- Extruder in new geometry ([#2553](https://github.com/reearth/reearth-flow/pull/2553)) [`41175a`](https://github.com/reearth/reearth-flow/commit/41175a)
- PLATEAU6 data-convert 03-frn-veg workflow (frn part) ([#2544](https://github.com/reearth/reearth-flow/pull/2544)) [`ccf4dc`](https://github.com/reearth/reearth-flow/commit/ccf4dc)

#### 🔧 Bug Fixes

- Use ring as the only rustls crypto provider ([#2617](https://github.com/reearth/reearth-flow/pull/2617)) [`36bede`](https://github.com/reearth/reearth-flow/commit/36bede)
- Write CityGML geometry only under a property its class declares ([#2588](https://github.com/reearth/reearth-flow/pull/2588)) [`511404`](https://github.com/reearth/reearth-flow/commit/511404)
- Migrate PLATEAU6 data-convert workflow tests to i-UR 4.0 ([#2599](https://github.com/reearth/reearth-flow/pull/2599)) [`427638`](https://github.com/reearth/reearth-flow/commit/427638)
- Bump glb-decompress to pin draco3d ([#2580](https://github.com/reearth/reearth-flow/pull/2580)) [`973a8a`](https://github.com/reearth/reearth-flow/commit/973a8a)
- PLATEAU6 data-convert full attribute preservation ([#2571](https://github.com/reearth/reearth-flow/pull/2571)) [`cf4210`](https://github.com/reearth/reearth-flow/commit/cf4210)
- Block SSRF via xsi:schemaLocation in XML Validator ([#2561](https://github.com/reearth/reearth-flow/pull/2561)) [`270e1c`](https://github.com/reearth/reearth-flow/commit/270e1c)

#### Miscellaneous Tasks

- Bump more dependencies to new major versions and drop unused ones ([#2613](https://github.com/reearth/reearth-flow/pull/2613)) [`bc5e96`](https://github.com/reearth/reearth-flow/commit/bc5e96)
- Bump engine dependencies including major versions ([#2611](https://github.com/reearth/reearth-flow/pull/2611)) [`2e455a`](https://github.com/reearth/reearth-flow/commit/2e455a)
- Remove objectlist reader files merged by mistake ([#2572](https://github.com/reearth/reearth-flow/pull/2572)) [`a460c1`](https://github.com/reearth/reearth-flow/commit/a460c1)
- Remove unused visualization tools in engine&#x2F;tools ([#2568](https://github.com/reearth/reearth-flow/pull/2568)) [`d7eab5`](https://github.com/reearth/reearth-flow/commit/d7eab5)

### ui

#### 🚀 Features

- Disable free team workspaces in Flow ([#2601](https://github.com/reearth/reearth-flow/pull/2601)) [`4f54cd`](https://github.com/reearth/reearth-flow/commit/4f54cd)
- Explain plan limits in the UI toasts and grey out hourly schedules ([#2606](https://github.com/reearth/reearth-flow/pull/2606)) [`38cf5c`](https://github.com/reearth/reearth-flow/commit/38cf5c)
- Add project alias, visibility, metadata and stars ([#2570](https://github.com/reearth/reearth-flow/pull/2570)) [`d60caa`](https://github.com/reearth/reearth-flow/commit/d60caa)

#### Miscellaneous Tasks

- Bump Node to 24.22.1 for October 2026 security release ([#2608](https://github.com/reearth/reearth-flow/pull/2608)) [`719ee3`](https://github.com/reearth/reearth-flow/commit/719ee3)
- Update packages for October 2026 [FLOW-DEV-301] ([#2564](https://github.com/reearth/reearth-flow/pull/2564)) [`2173f6`](https://github.com/reearth/reearth-flow/commit/2173f6)

### websocket-go

#### Miscellaneous Tasks

- Always verify websocket connections ([#2582](https://github.com/reearth/reearth-flow/pull/2582)) [`54c22e`](https://github.com/reearth/reearth-flow/commit/54c22e)

### 

#### Miscellaneous Tasks

- Bump Rust toolchain to 1.99.1 ([#2607](https://github.com/reearth/reearth-flow/pull/2607)) [`8f9721`](https://github.com/reearth/reearth-flow/commit/8f9721)

## 0.1.0-alpha.34 - 2026-10-13

### Misc


### api

#### 🚀 Features

- Send a valid workspace alias instead of the display name ([#2517](https://github.com/reearth/reearth-flow/pull/2517)) [`8f2651`](https://github.com/reearth/reearth-flow/commit/8f2651)

#### 🔧 Bug Fixes

- Authorize batched Fetch per item&[#39](https://github.com/reearth/reearth-flow/pull/39);s own workspace ([#2522](https://github.com/reearth/reearth-flow/pull/2522)) [`726257`](https://github.com/reearth/reearth-flow/commit/726257)

### engine

#### 🚀 Features

- Add the plateau6 cons quality check ([#2555](https://github.com/reearth/reearth-flow/pull/2555)) [`fd39ab`](https://github.com/reearth/reearth-flow/commit/fd39ab)
- Add the plateau6 brid-tun-ubld quality check ([#2541](https://github.com/reearth/reearth-flow/pull/2541)) [`f4511f`](https://github.com/reearth/reearth-flow/commit/f4511f)

### ui

#### 🚀 Features

- Show a port&[#39](https://github.com/reearth/reearth-flow/pull/39);s rendered tiles on a map in the debug panel ([#2546](https://github.com/reearth/reearth-flow/pull/2546)) [`2e2e9f`](https://github.com/reearth/reearth-flow/commit/2e2e9f)
- Show a debug row&[#39](https://github.com/reearth/reearth-flow/pull/39);s details beside the table and open it in 3D ([#2545](https://github.com/reearth/reearth-flow/pull/2545)) [`f50bb6`](https://github.com/reearth/reearth-flow/commit/f50bb6)

#### 🔧 Bug Fixes

- Add navaraWorkerWasm plugin to handle WebAssembly assets ([#2559](https://github.com/reearth/reearth-flow/pull/2559)) [`e09dbf`](https://github.com/reearth/reearth-flow/commit/e09dbf)

#### Miscellaneous Tasks

- Replace discord icon with new community icon ([#2552](https://github.com/reearth/reearth-flow/pull/2552)) [`a0205c`](https://github.com/reearth/reearth-flow/commit/a0205c)
- Remove the legacy preview from the debug panel ([#2550](https://github.com/reearth/reearth-flow/pull/2550)) [`729515`](https://github.com/reearth/reearth-flow/commit/729515)

###

## 0.1.0-alpha.33 - 2026-10-08

### Misc

#### 🚀 Features

- Quantization param for cesium 3Dtiles Writer and Gltf Writer ([#2489](https://github.com/reearth/reearth-flow/pull/2489)) [`a2ea59`](https://github.com/reearth/reearth-flow/commit/a2ea59)

#### 🔧 Bug Fixes

- Clear govulncheck GO-2026-6505 and repair the scheduled e2e run ([#2536](https://github.com/reearth/reearth-flow/pull/2536)) [`b321f6`](https://github.com/reearth/reearth-flow/commit/b321f6)

### actions-pinned

#### 🔧 Bug Fixes

- Pin GitHub Actions to commit SHA ([#2349](https://github.com/reearth/reearth-flow/pull/2349)) [`2bdb99`](https://github.com/reearth/reearth-flow/commit/2bdb99)

### api

#### 🚀 Features

- Add intermediate data view interface and related error handling [FLOW-DEV-257] ([#2465](https://github.com/reearth/reearth-flow/pull/2465)) [`549e72`](https://github.com/reearth/reearth-flow/commit/549e72)

#### 🔧 Bug Fixes

- Check the action the edge policy grants for intermediate data views ([#2534](https://github.com/reearth/reearth-flow/pull/2534)) [`7b8d58`](https://github.com/reearth/reearth-flow/commit/7b8d58)
- Single-quote batch worker commands and refuse storage path traversal ([#2515](https://github.com/reearth/reearth-flow/pull/2515)) [`491590`](https://github.com/reearth/reearth-flow/commit/491590)

### api, subscriber


### api,engine

#### 🚀 Features

- Count and report features the vector-tile size cap leaves out ([#2519](https://github.com/reearth/reearth-flow/pull/2519)) [`6fb2a1`](https://github.com/reearth/reearth-flow/commit/6fb2a1)

#### 🔧 Bug Fixes

- Bound view renders and give vector-tile views absolute tile URLs ([#2516](https://github.com/reearth/reearth-flow/pull/2516)) [`9c0f63`](https://github.com/reearth/reearth-flow/commit/9c0f63)

### ci

#### 🔧 Bug Fixes

- Use locked install commands in CI workflows ([#2348](https://github.com/reearth/reearth-flow/pull/2348)) [`b6c9ef`](https://github.com/reearth/reearth-flow/commit/b6c9ef)

### engine

#### 🚀 Features

- Let the CityGML Writer read its inputs from configurable attribute keys ([#2527](https://github.com/reearth/reearth-flow/pull/2527)) [`60c2ec`](https://github.com/reearth/reearth-flow/commit/60c2ec)
- Add the plateau6 lsld quality check ([#2525](https://github.com/reearth/reearth-flow/pull/2525)) [`38af86`](https://github.com/reearth/reearth-flow/commit/38af86)
- Port cesium writer loose quadtree from plateau5 ([#2524](https://github.com/reearth/reearth-flow/pull/2524)) [`aead5e`](https://github.com/reearth/reearth-flow/commit/aead5e)
- Keep the codelist path in the CityGML readers and audit them against the action standard ([#2498](https://github.com/reearth/reearth-flow/pull/2498)) [`77c4da`](https://github.com/reearth/reearth-flow/commit/77c4da)
- Port CityGML Writer to unified geometry ([#2355](https://github.com/reearth/reearth-flow/pull/2355)) [`98591f`](https://github.com/reearth/reearth-flow/commit/98591f)
- Add the plateau6 08-dem quality check ([#2508](https://github.com/reearth/reearth-flow/pull/2508)) [`b29519`](https://github.com/reearth/reearth-flow/commit/b29519)
- Automatic enum type in cesium writer ([#2504](https://github.com/reearth/reearth-flow/pull/2504)) [`4eabe9`](https://github.com/reearth/reearth-flow/commit/4eabe9)
- Czml reader in new geometry ([#2468](https://github.com/reearth/reearth-flow/pull/2468)) [`3ed1f1`](https://github.com/reearth/reearth-flow/commit/3ed1f1)
- Czml writer in new geometry ([#2444](https://github.com/reearth/reearth-flow/pull/2444)) [`eb206f`](https://github.com/reearth/reearth-flow/commit/eb206f)
- Add the plateau6 06-fld quality check ([#2499](https://github.com/reearth/reearth-flow/pull/2499)) [`0e3d16`](https://github.com/reearth/reearth-flow/commit/0e3d16)
- Render-view subcommand and route on the worker ([#2479](https://github.com/reearth/reearth-flow/pull/2479)) [`567b2d`](https://github.com/reearth/reearth-flow/commit/567b2d)
- Add the plateau6 05-luse-urf-area quality check ([#2481](https://github.com/reearth/reearth-flow/pull/2481)) [`aecdc1`](https://github.com/reearth/reearth-flow/commit/aecdc1)

#### 🔧 Bug Fixes

- Minor cesium writer and workflow issue fixes ([#2501](https://github.com/reearth/reearth-flow/pull/2501)) [`10742a`](https://github.com/reearth/reearth-flow/commit/10742a)
- Count the features a fatal diagnostic stands for ([#2491](https://github.com/reearth/reearth-flow/pull/2491)) [`d0546b`](https://github.com/reearth/reearth-flow/commit/d0546b)
- Report every node&[#39](https://github.com/reearth/reearth-flow/pull/39);s outcome when a run fails ([#2488](https://github.com/reearth/reearth-flow/pull/2488)) [`1888ec`](https://github.com/reearth/reearth-flow/commit/1888ec)
- Preserve diagnostic fidelity in terminal failure reporting ([#2487](https://github.com/reearth/reearth-flow/pull/2487)) [`170fc0`](https://github.com/reearth/reearth-flow/commit/170fc0)
- Implement cesium metadata type and fix feature welding ([#2486](https://github.com/reearth/reearth-flow/pull/2486)) [`5f5fb6`](https://github.com/reearth/reearth-flow/commit/5f5fb6)
- Measured size based composing for tile composition ([#2480](https://github.com/reearth/reearth-flow/pull/2480)) [`c9729f`](https://github.com/reearth/reearth-flow/commit/c9729f)
- Add cesium writer &#x60;properties&#x60; and fix PLATEAU6 attributes ([#2478](https://github.com/reearth/reearth-flow/pull/2478)) [`ac3096`](https://github.com/reearth/reearth-flow/commit/ac3096)

#### 📖 Documentation

- Add a diagnostics criterion to the action standard ([#2494](https://github.com/reearth/reearth-flow/pull/2494)) [`76f01f`](https://github.com/reearth/reearth-flow/commit/76f01f)

#### Miscellaneous Tasks

- Split the legacy CityGML workflow tests into their own task ([#2537](https://github.com/reearth/reearth-flow/pull/2537)) [`b93451`](https://github.com/reearth/reearth-flow/commit/b93451)
- Add gltf generator field ([#2496](https://github.com/reearth/reearth-flow/pull/2496)) [`53e2b2`](https://github.com/reearth/reearth-flow/commit/53e2b2)

### harden-runner-required

#### 🔧 Bug Fixes

- Add step-security&#x2F;harden-runner to workflow jobs ([#2347](https://github.com/reearth/reearth-flow/pull/2347)) [`ca7114`](https://github.com/reearth/reearth-flow/commit/ca7114)

### ui

#### 🚀 Features

- Allow users to duplicate projects across workspaces [FLOW-DEV-259] ([#2539](https://github.com/reearth/reearth-flow/pull/2539)) [`225f4a`](https://github.com/reearth/reearth-flow/commit/225f4a)
- Implement workflow hierarchy management and lineage tracking [FLOW-DEV-290] ([#2531](https://github.com/reearth/reearth-flow/pull/2531)) [`d0766b`](https://github.com/reearth/reearth-flow/commit/d0766b)
- Add a Re:Earth ecosystem navigator to the dashboard and editor ([#2514](https://github.com/reearth/reearth-flow/pull/2514)) [`61c3f2`](https://github.com/reearth/reearth-flow/commit/61c3f2)
- Flag changes since the last deployment in the editor ([#2505](https://github.com/reearth/reearth-flow/pull/2505)) [`31a4ba`](https://github.com/reearth/reearth-flow/commit/31a4ba)
- Debug run timer and deploy popover link to deployment details ([#2503](https://github.com/reearth/reearth-flow/pull/2503)) [`3a2a0e`](https://github.com/reearth/reearth-flow/commit/3a2a0e)
- Add storybook stories and fixtures for SchemaForm components [FLOW_DEV-287] ([#2492](https://github.com/reearth/reearth-flow/pull/2492)) [`b89b66`](https://github.com/reearth/reearth-flow/commit/b89b66)
- Surface engine diagnostics on job details and debug panel [FLOW-DEV-237] ([#2401](https://github.com/reearth/reearth-flow/pull/2401)) [`5181e0`](https://github.com/reearth/reearth-flow/commit/5181e0)
- RJSF removal and new schema form validation added [FLOW-DEV-261] ([#2482](https://github.com/reearth/reearth-flow/pull/2482)) [`e3d85f`](https://github.com/reearth/reearth-flow/commit/e3d85f)

#### 🔧 Bug Fixes

- Implement scroll behavior for LogsTable and add LogsConsole tests [FLOW-DEV-285] ([#2530](https://github.com/reearth/reearth-flow/pull/2530)) [`4e6444`](https://github.com/reearth/reearth-flow/commit/4e6444)
- Batch node fly to fix, note node background colour fix, locked canvas debug run fix [FLOW-DEV-291] ([#2529](https://github.com/reearth/reearth-flow/pull/2529)) [`95a654`](https://github.com/reearth/reearth-flow/commit/95a654)

#### 🧪 Testing

- Align e2e with the Output Data panel, PLATEAU4 catalog, and CityGML 2 reader ([#2483](https://github.com/reearth/reearth-flow/pull/2483)) [`327cb0`](https://github.com/reearth/reearth-flow/commit/327cb0)
- Deflake undo&#x2F;redo e2e when node measurement lands as a separate undo step ([#2477](https://github.com/reearth/reearth-flow/pull/2477)) [`88e650`](https://github.com/reearth/reearth-flow/commit/88e650)

#### Miscellaneous Tasks

- September Dependency Updates [FLOW-DEV-288] ([#2495](https://github.com/reearth/reearth-flow/pull/2495)) [`5928fe`](https://github.com/reearth/reearth-flow/commit/5928fe)

### websocket-go

#### 🚀 Features

- Exclude catch-up replay from relay latency ([#2506](https://github.com/reearth/reearth-flow/pull/2506)) [`9fab6c`](https://github.com/reearth/reearth-flow/commit/9fab6c)
- Postgress unlogged tables POC ([#2497](https://github.com/reearth/reearth-flow/pull/2497)) [`e0fd38`](https://github.com/reearth/reearth-flow/commit/e0fd38)

#### 🔧 Bug Fixes

- Update x&#x2F;text to resolve CI vulnerability failure ([#2538](https://github.com/reearth/reearth-flow/pull/2538)) [`f82309`](https://github.com/reearth/reearth-flow/commit/f82309)

### 

#### 🚀 Features

- Quantization param for cesium 3Dtiles Writer and Gltf Writer ([#2489](https://github.com/reearth/reearth-flow/pull/2489)) [`a2ea59`](https://github.com/reearth/reearth-flow/commit/a2ea59)

#### 🔧 Bug Fixes

- Clear govulncheck GO-2026-6505 and repair the scheduled e2e run ([#2536](https://github.com/reearth/reearth-flow/pull/2536)) [`b321f6`](https://github.com/reearth/reearth-flow/commit/b321f6)

## 0.1.0-alpha.32 - 2026-09-15

### Misc

#### 🚀 Features

- More migration of plateau4 qc ([#2460](https://github.com/reearth/reearth-flow/pull/2460)) [`4f776b`](https://github.com/reearth/reearth-flow/commit/4f776b)
- Geometry identifier and PLATEAU bldg part connectivity ([#2449](https://github.com/reearth/reearth-flow/pull/2449)) [`ba5dee`](https://github.com/reearth/reearth-flow/commit/ba5dee)

#### 

-  test(ui): use Feature CityGML 2 Reader in plateau e2e and bump allure to 3.17.0 ([#2476](https://github.com/reearth/reearth-flow/pull/2476)) [`fe20f7`](https://github.com/reearth/reearth-flow/commit/fe20f7)

### api

#### 🚀 Features

- Expose the CityGML source readers and the PLATEAU 4&#x2F;6 actions ([#2470](https://github.com/reearth/reearth-flow/pull/2470)) [`178c73`](https://github.com/reearth/reearth-flow/commit/178c73)

### engine

#### 🚀 Features

- Add the plateau6 04-frn-veg quality check ([#2474](https://github.com/reearth/reearth-flow/pull/2474)) [`e5c0d8`](https://github.com/reearth/reearth-flow/commit/e5c0d8)
- Citygml source readers in new geometry ([#2464](https://github.com/reearth/reearth-flow/pull/2464)) [`f5a464`](https://github.com/reearth/reearth-flow/commit/f5a464)
- 2D view for intermediate data ([#2455](https://github.com/reearth/reearth-flow/pull/2455)) [`dbbdc1`](https://github.com/reearth/reearth-flow/commit/dbbdc1)
- Wire L-bldg-02 BuildingPart connectivity into plateau6 QC ([#2461](https://github.com/reearth/reearth-flow/pull/2461)) [`bfd84c`](https://github.com/reearth/reearth-flow/commit/bfd84c)
- PLATEAU6 data-convert 02-tran workflow ([#2417](https://github.com/reearth/reearth-flow/pull/2417)) [`fecbd4`](https://github.com/reearth/reearth-flow/commit/fecbd4)
- Run destination mesh code check on new geometry ([#2456](https://github.com/reearth/reearth-flow/pull/2456)) [`89922e`](https://github.com/reearth/reearth-flow/commit/89922e)
- Grid divider in new geometry ([#2433](https://github.com/reearth/reearth-flow/pull/2433)) [`09ca11`](https://github.com/reearth/reearth-flow/commit/09ca11)

#### 🔧 Bug Fixes

- Populate help field for internal.* error codes ([#2475](https://github.com/reearth/reearth-flow/pull/2475)) [`0fc2eb`](https://github.com/reearth/reearth-flow/commit/0fc2eb)
- Align plateau6 03-tran QC outputs with original workspace ([#2469](https://github.com/reearth/reearth-flow/pull/2469)) [`2b04f4`](https://github.com/reearth/reearth-flow/commit/2b04f4)
- Nested attribute type should align attribute type ([#2463](https://github.com/reearth/reearth-flow/pull/2463)) [`f0ba89`](https://github.com/reearth/reearth-flow/commit/f0ba89)

#### ✨ Refactor

- Audit Feature Writer and Geometry Filter ([#2471](https://github.com/reearth/reearth-flow/pull/2471)) [`4d1f59`](https://github.com/reearth/reearth-flow/commit/4d1f59)

### ui

#### 🚀 Features

- Implement artifact download functionality with ZIP support [FLOW-DEV-258] ([#2467](https://github.com/reearth/reearth-flow/pull/2467)) [`387bb9`](https://github.com/reearth/reearth-flow/commit/387bb9)

#### 🔧 Bug Fixes

- Enhance workspace selection dropdown with scrollable content ([#2457](https://github.com/reearth/reearth-flow/pull/2457)) [`5edde8`](https://github.com/reearth/reearth-flow/commit/5edde8)
- Add default batch node constants and integrate into layout logic to ensure parents and children are kept [FLOW-DEV-255] ([#2452](https://github.com/reearth/reearth-flow/pull/2452)) [`58a248`](https://github.com/reearth/reearth-flow/commit/58a248)

### 

#### 🚀 Features

- More migration of plateau4 qc ([#2460](https://github.com/reearth/reearth-flow/pull/2460)) [`4f776b`](https://github.com/reearth/reearth-flow/commit/4f776b)
- Geometry identifier and PLATEAU bldg part connectivity ([#2449](https://github.com/reearth/reearth-flow/pull/2449)) [`ba5dee`](https://github.com/reearth/reearth-flow/commit/ba5dee)

#### 

-  test(ui): use Feature CityGML 2 Reader in plateau e2e and bump allure to 3.17.0 ([#2476](https://github.com/reearth/reearth-flow/pull/2476)) [`fe20f7`](https://github.com/reearth/reearth-flow/commit/fe20f7)

## 0.1.0-alpha.31 - 2026-09-08

### Server

#### 🚀 Features

- Ingest and expose engine diagnostics ([#2271](https://github.com/reearth/reearth-flow/pull/2271)) [`ac06fc`](https://github.com/reearth/reearth-flow/commit/ac06fc)

### Misc

#### 🚀 Features

- Bufferer in new geometry ([#2370](https://github.com/reearth/reearth-flow/pull/2370)) [`754b13`](https://github.com/reearth/reearth-flow/commit/754b13)

### api

#### 🚀 Features

- OpenTelemetry tracing with OTLP exporters and dependency instrumentation ([#2371](https://github.com/reearth/reearth-flow/pull/2371)) [`c5fd9e`](https://github.com/reearth/reearth-flow/commit/c5fd9e)
- Add nine actions to the base action palette ([#2356](https://github.com/reearth/reearth-flow/pull/2356)) [`5b14ab`](https://github.com/reearth/reearth-flow/commit/5b14ab)
- Enable self-seeded Postgres bootstrap for Flow ([#2252](https://github.com/reearth/reearth-flow/pull/2252)) [`a4669f`](https://github.com/reearth/reearth-flow/commit/a4669f)

#### 🔧 Bug Fixes

- Forward the diagnostics topic and enable flag to batch workers ([#2427](https://github.com/reearth/reearth-flow/pull/2427)) [`554564`](https://github.com/reearth/reearth-flow/commit/554564)
- Report RUNNING for jobs executing on the cloud run worker ([#2424](https://github.com/reearth/reearth-flow/pull/2424)) [`d78237`](https://github.com/reearth/reearth-flow/commit/d78237)
- Let anyone fetch a shared project by its token ([#2423](https://github.com/reearth/reearth-flow/pull/2423)) [`7a87cc`](https://github.com/reearth/reearth-flow/commit/7a87cc)
- Let readers and writers trigger a debug run ([#2414](https://github.com/reearth/reearth-flow/pull/2414)) [`762ef1`](https://github.com/reearth/reearth-flow/commit/762ef1)
- Make the workspace-role guard&[#39](https://github.com/reearth/reearth-flow/pull/39);s blind spots visible and safe ([#2408](https://github.com/reearth/reearth-flow/pull/2408)) [`9d0782`](https://github.com/reearth/reearth-flow/commit/9d0782)
- Authorize workspace update, delete and member changes ([#2407](https://github.com/reearth/reearth-flow/pull/2407)) [`5a3235`](https://github.com/reearth/reearth-flow/commit/5a3235)
- Enforce the caller&[#39](https://github.com/reearth/reearth-flow/pull/39);s workspace role on permission checks ([#2406](https://github.com/reearth/reearth-flow/pull/2406)) [`7390b2`](https://github.com/reearth/reearth-flow/commit/7390b2)
- Stop readers from persisting writes to project documents ([#2402](https://github.com/reearth/reearth-flow/pull/2402)) [`cc53b5`](https://github.com/reearth/reearth-flow/commit/cc53b5)
- Stop batched Fetch from crashing on a nil-padded first element ([#2400](https://github.com/reearth/reearth-flow/pull/2400)) [`d9aa44`](https://github.com/reearth/reearth-flow/commit/d9aa44)
- Give initEcho test the client the boot-time container needs ([#2399](https://github.com/reearth/reearth-flow/pull/2399)) [`7cc06e`](https://github.com/reearth/reearth-flow/commit/7cc06e)
- Make deployment pagination test independent of build timing ([#2393](https://github.com/reearth/reearth-flow/pull/2393)) [`cb3413`](https://github.com/reearth/reearth-flow/commit/cb3413)
- Bound request body sizes on graphql and other routes ([#2380](https://github.com/reearth/reearth-flow/pull/2380)) [`40b932`](https://github.com/reearth/reearth-flow/commit/40b932)
- Scope cms permission checks to the owning workspace ([#2379](https://github.com/reearth/reearth-flow/pull/2379)) [`30b252`](https://github.com/reearth/reearth-flow/commit/30b252)
- Surface asset upload signing and config errors instead of a generic error ([#2381](https://github.com/reearth/reearth-flow/pull/2381)) [`913d2c`](https://github.com/reearth/reearth-flow/commit/913d2c)
- Detach failJob recovery write from a cancelled context ([#2377](https://github.com/reearth/reearth-flow/pull/2377)) [`5a2146`](https://github.com/reearth/reearth-flow/commit/5a2146)
- Delete asset object only after commit ([#2376](https://github.com/reearth/reearth-flow/pull/2376)) [`9b3080`](https://github.com/reearth/reearth-flow/commit/9b3080)
- Delete websocket document only after project delete commits ([#2375](https://github.com/reearth/reearth-flow/pull/2375)) [`52bd66`](https://github.com/reearth/reearth-flow/commit/52bd66)
- Scope PreviewSchema authorization to the project&[#39](https://github.com/reearth/reearth-flow/pull/39);s workspace ([#2374](https://github.com/reearth/reearth-flow/pull/2374)) [`23b50c`](https://github.com/reearth/reearth-flow/commit/23b50c)
- Authorize document operations against the deployed policy ([#2359](https://github.com/reearth/reearth-flow/pull/2359)) [`246880`](https://github.com/reearth/reearth-flow/commit/246880)
- Authorize the document&#x2F;websocket GraphQL operations ([#2341](https://github.com/reearth/reearth-flow/pull/2341)) [`6465e9`](https://github.com/reearth/reearth-flow/commit/6465e9)
- Move cloud dispatch and object deletion out of retried transactions ([#2323](https://github.com/reearth/reearth-flow/pull/2323)) [`d2fd9a`](https://github.com/reearth/reearth-flow/commit/d2fd9a)
- Stop the documented dbmigrate seed recipe from silently doing nothing ([#2322](https://github.com/reearth/reearth-flow/pull/2322)) [`f63505`](https://github.com/reearth/reearth-flow/commit/f63505)

#### ⚡️ Performance

- Batch project and job field resolvers through dataloaders ([#2391](https://github.com/reearth/reearth-flow/pull/2391)) [`12725c`](https://github.com/reearth/reearth-flow/commit/12725c)
- Cache workspace alias and memoize permission verdicts per operation ([#2389](https://github.com/reearth/reearth-flow/pull/2389)) [`8755ea`](https://github.com/reearth/reearth-flow/commit/8755ea)
- Add composite indexes for workspace list query sort shapes ([#2387](https://github.com/reearth/reearth-flow/pull/2387)) [`f69c9c`](https://github.com/reearth/reearth-flow/commit/f69c9c)

#### ✨ Refactor

- Build usecase container once at boot ([#2386](https://github.com/reearth/reearth-flow/pull/2386)) [`06d82c`](https://github.com/reearth/reearth-flow/commit/06d82c)

#### Miscellaneous Tasks

- Drop the node status topic and dead propagation delay plumbing ([#2441](https://github.com/reearth/reearth-flow/pull/2441)) [`3c758f`](https://github.com/reearth/reearth-flow/commit/3c758f)
- Remove dead edge_executions read path and gen-thrift target ([#2388](https://github.com/reearth/reearth-flow/pull/2388)) [`d17f5e`](https://github.com/reearth/reearth-flow/commit/d17f5e)

### api, subscriber

#### 🚀 Features

- PostgreSQL support, with the schema moved to a shared db module ([#2324](https://github.com/reearth/reearth-flow/pull/2324)) [`66accc`](https://github.com/reearth/reearth-flow/commit/66accc)

### api, websocket

#### 🚀 Features

- Snapshot-backed version history (backend) ([#2338](https://github.com/reearth/reearth-flow/pull/2338)) [`2f9ae6`](https://github.com/reearth/reearth-flow/commit/2f9ae6)

### api,subscriber

#### 🔧 Bug Fixes

- Stop logging database credentials in the config dump ([#2328](https://github.com/reearth/reearth-flow/pull/2328)) [`531f05`](https://github.com/reearth/reearth-flow/commit/531f05)

### engine

#### 🚀 Features

- Remove building part connectivity checker and implement transitive link resolver ([#2448](https://github.com/reearth/reearth-flow/pull/2448)) [`5d22c6`](https://github.com/reearth/reearth-flow/commit/5d22c6)
- Run plateau6 qc(bldg) on new geometry ([#2447](https://github.com/reearth/reearth-flow/pull/2447)) [`21fdbc`](https://github.com/reearth/reearth-flow/commit/21fdbc)
- Add plateau6 03-tran quality check workflow ([#2445](https://github.com/reearth/reearth-flow/pull/2445)) [`57cbb5`](https://github.com/reearth/reearth-flow/commit/57cbb5)
- Add network egress control and audit HTTP Caller ([#2425](https://github.com/reearth/reearth-flow/pull/2425)) [`e9d0bb`](https://github.com/reearth/reearth-flow/commit/e9d0bb)
- Carry node identity on synthesized failure diagnostics ([#2434](https://github.com/reearth/reearth-flow/pull/2434)) [`48b929`](https://github.com/reearth/reearth-flow/commit/48b929)
- Run plateau4 qc(tran) on new geometry ([#2421](https://github.com/reearth/reearth-flow/pull/2421)) [`23b96d`](https://github.com/reearth/reearth-flow/commit/23b96d)
- Csv reader in new geometry ([#2405](https://github.com/reearth/reearth-flow/pull/2405)) [`713bf8`](https://github.com/reearth/reearth-flow/commit/713bf8)
- Area calculator in new geometry ([#2385](https://github.com/reearth/reearth-flow/pull/2385)) [`8d70a1`](https://github.com/reearth/reearth-flow/commit/8d70a1)
- Migrate Spatial Filter to new geometry ([#2410](https://github.com/reearth/reearth-flow/pull/2410)) [`b31a48`](https://github.com/reearth/reearth-flow/commit/b31a48)
- Migrate plateau4 qc bldg to new geometry ([#2404](https://github.com/reearth/reearth-flow/pull/2404)) [`5f5419`](https://github.com/reearth/reearth-flow/commit/5f5419)
- PLATEAU6 data-convert 02-tran workflow (road) ([#2382](https://github.com/reearth/reearth-flow/pull/2382)) [`052d76`](https://github.com/reearth/reearth-flow/commit/052d76)
- Port Elevation Extractor to new geometry ([#2384](https://github.com/reearth/reearth-flow/pull/2384)) [`b3fa2b`](https://github.com/reearth/reearth-flow/commit/b3fa2b)
- Boundary extractor in new geometry ([#2369](https://github.com/reearth/reearth-flow/pull/2369)) [`3e7803`](https://github.com/reearth/reearth-flow/commit/3e7803)
- Structured diagnostics, disposition policy, and run summary ([#2270](https://github.com/reearth/reearth-flow/pull/2270)) [`99ec20`](https://github.com/reearth/reearth-flow/commit/99ec20)
- MVTWriter new-geometry implementation with PLATEAU6 dc&#x2F;02-tran init ([#2360](https://github.com/reearth/reearth-flow/pull/2360)) [`018993`](https://github.com/reearth/reearth-flow/commit/018993)
- Feature writer in new geometry ([#2372](https://github.com/reearth/reearth-flow/pull/2372)) [`5e6b73`](https://github.com/reearth/reearth-flow/commit/5e6b73)
- Port Dissolver to new geometry ([#2368](https://github.com/reearth/reearth-flow/pull/2368)) [`ac532f`](https://github.com/reearth/reearth-flow/commit/ac532f)
- Port CSV Writer to new geometry ([#2357](https://github.com/reearth/reearth-flow/pull/2357)) [`3ad73e`](https://github.com/reearth/reearth-flow/commit/3ad73e)
- Shapefile reader and writer in new geometry ([#2361](https://github.com/reearth/reearth-flow/pull/2361)) [`06ac50`](https://github.com/reearth/reearth-flow/commit/06ac50)
- Footprint replacer for new geometry ([#2364](https://github.com/reearth/reearth-flow/pull/2364)) [`dfb15d`](https://github.com/reearth/reearth-flow/commit/dfb15d)
- Add new-geometry support to GeometryCoercer ([#2362](https://github.com/reearth/reearth-flow/pull/2362)) [`60cb0f`](https://github.com/reearth/reearth-flow/commit/60cb0f)
- PLATEAU6 data-convert 01-bldg flattened attributes ([#2353](https://github.com/reearth/reearth-flow/pull/2353)) [`9bb71b`](https://github.com/reearth/reearth-flow/commit/9bb71b)
- Csg in new geometry ([#2342](https://github.com/reearth/reearth-flow/pull/2342)) [`36ae8d`](https://github.com/reearth/reearth-flow/commit/36ae8d)
- Supplying geoid models ([#2346](https://github.com/reearth/reearth-flow/pull/2346)) [`186c45`](https://github.com/reearth/reearth-flow/commit/186c45)
- Port GeoJSON writers to new geometry ([#2339](https://github.com/reearth/reearth-flow/pull/2339)) [`6fae75`](https://github.com/reearth/reearth-flow/commit/6fae75)
- Cesium writer targetTileSize and sub-tile splitting ([#2330](https://github.com/reearth/reearth-flow/pull/2330)) [`ff5896`](https://github.com/reearth/reearth-flow/commit/ff5896)
- PLATEAU6 data-convert 01-bldg basic attributes ([#2327](https://github.com/reearth/reearth-flow/pull/2327)) [`e2bd2b`](https://github.com/reearth/reearth-flow/commit/e2bd2b)
- Overlays for new geometry ([#2329](https://github.com/reearth/reearth-flow/pull/2329)) [`37b245`](https://github.com/reearth/reearth-flow/commit/37b245)
- Migrarte workflow tests ([#2331](https://github.com/reearth/reearth-flow/pull/2331)) [`dcb0ed`](https://github.com/reearth/reearth-flow/commit/dcb0ed)
- Generating 3D views for intermediate data ([#2326](https://github.com/reearth/reearth-flow/pull/2326)) [`146c67`](https://github.com/reearth/reearth-flow/commit/146c67)
- Consume glTF extensions in new-geometry reader (structural metadata, mesh features, PBR maps, Draco detection) ([#2316](https://github.com/reearth/reearth-flow/pull/2316)) [`f3dd21`](https://github.com/reearth/reearth-flow/commit/f3dd21)
- Interdata with new geometry ([#2303](https://github.com/reearth/reearth-flow/pull/2303)) [`35d9ad`](https://github.com/reearth/reearth-flow/commit/35d9ad)
- Support Hole Counter and Hole Extractor in new-geometry ([#2321](https://github.com/reearth/reearth-flow/pull/2321)) [`b79d53`](https://github.com/reearth/reearth-flow/commit/b79d53)
- 3D rasterization test for PLATEAU6 01-bldg data-convert workflow ([#2320](https://github.com/reearth/reearth-flow/pull/2320)) [`31a9ee`](https://github.com/reearth/reearth-flow/commit/31a9ee)
- Support Geometry Filter in new-geometry with detailed type mode ([#2310](https://github.com/reearth/reearth-flow/pull/2310)) [`1b0e0a`](https://github.com/reearth/reearth-flow/commit/1b0e0a)
- PLATEAU6 data-convert 01-bldg workflow initialization ([#2307](https://github.com/reearth/reearth-flow/pull/2307)) [`ef235a`](https://github.com/reearth/reearth-flow/commit/ef235a)
- Port OBJ Reader to new-geometry (PolygonMesh3D + MTL Phong appearances) ([#2296](https://github.com/reearth/reearth-flow/pull/2296)) [`ebb42c`](https://github.com/reearth/reearth-flow/commit/ebb42c)
- Extractor and replacer in new geometry ([#2308](https://github.com/reearth/reearth-flow/pull/2308)) [`708623`](https://github.com/reearth/reearth-flow/commit/708623)
- Offsetter in new-geometry ([#2301](https://github.com/reearth/reearth-flow/pull/2301)) [`e7906a`](https://github.com/reearth/reearth-flow/commit/e7906a)
- Remover in new geometry ([#2306](https://github.com/reearth/reearth-flow/pull/2306)) [`bfb6f0`](https://github.com/reearth/reearth-flow/commit/bfb6f0)
- Migrate Two Dimension Forcer to new geometry ([#2294](https://github.com/reearth/reearth-flow/pull/2294)) [`7352af`](https://github.com/reearth/reearth-flow/commit/7352af)

#### 🔧 Bug Fixes

- Remove redundant source intermediate ([#2439](https://github.com/reearth/reearth-flow/pull/2439)) [`6856b1`](https://github.com/reearth/reearth-flow/commit/6856b1)
- Citygml parser axis order ([#2446](https://github.com/reearth/reearth-flow/pull/2446)) [`1549e2`](https://github.com/reearth/reearth-flow/commit/1549e2)
- Clean up codelist error logs in plateau4 bldg QC tests ([#2443](https://github.com/reearth/reearth-flow/pull/2443)) [`f6e722`](https://github.com/reearth/reearth-flow/commit/f6e722)
- Stop publishing node status events entirely ([#2440](https://github.com/reearth/reearth-flow/pull/2440)) [`ee2d16`](https://github.com/reearth/reearth-flow/commit/ee2d16)
- Give the mapper actions&[#39](https://github.com/reearth/reearth-flow/pull/39); value parameters a renderable type ([#2426](https://github.com/reearth/reearth-flow/pull/2426)) [`44a42c`](https://github.com/reearth/reearth-flow/commit/44a42c)
- Ship terminal diagnostics for runs whose runner errored out ([#2432](https://github.com/reearth/reearth-flow/pull/2432)) [`13b975`](https://github.com/reearth/reearth-flow/commit/13b975)
- Normalise glTF Y-up positions to Z-up in the reader ([#2354](https://github.com/reearth/reearth-flow/pull/2354)) [`2ebe65`](https://github.com/reearth/reearth-flow/commit/2ebe65)
- Bind-mount schema&#x2F; in worker and cli Docker builds ([#2383](https://github.com/reearth/reearth-flow/pull/2383)) [`c40961`](https://github.com/reearth/reearth-flow/commit/c40961)
- Keep proj.db reachable when grid search paths are set ([#2366](https://github.com/reearth/reearth-flow/pull/2366)) [`5d7fe6`](https://github.com/reearth/reearth-flow/commit/5d7fe6)
- New-geom single elevation ([#2299](https://github.com/reearth/reearth-flow/pull/2299)) [`2b4cfc`](https://github.com/reearth/reearth-flow/commit/2b4cfc)

#### 📖 Documentation

- FlowExpr extension spec for flow attributes&#x2F;env ([#2314](https://github.com/reearth/reearth-flow/pull/2314)) [`fbdfab`](https://github.com/reearth/reearth-flow/commit/fbdfab)

#### ✨ Refactor

- Audit Spatial Filter and expose it in the base palette ([#2437](https://github.com/reearth/reearth-flow/pull/2437)) [`e3e5e7`](https://github.com/reearth/reearth-flow/commit/e3e5e7)
- Apply action standard to CSV Reader and expose it ([#2438](https://github.com/reearth/reearth-flow/pull/2438)) [`528af6`](https://github.com/reearth/reearth-flow/commit/528af6)
- Audit Area Calculator and expose it in the base palette ([#2428](https://github.com/reearth/reearth-flow/pull/2428)) [`7e6efd`](https://github.com/reearth/reearth-flow/commit/7e6efd)
- Audit the Elevation Extractor and Shapefile actions ([#2413](https://github.com/reearth/reearth-flow/pull/2413)) [`b05f56`](https://github.com/reearth/reearth-flow/commit/b05f56)
- Re-check Bufferer and expose it in the base palette ([#2422](https://github.com/reearth/reearth-flow/pull/2422)) [`d5e0e7`](https://github.com/reearth/reearth-flow/commit/d5e0e7)
- Audit the overlay, CSG and Excel actions ([#2396](https://github.com/reearth/reearth-flow/pull/2396)) [`512804`](https://github.com/reearth/reearth-flow/commit/512804)
- Audit the list and feature utility actions ([#2397](https://github.com/reearth/reearth-flow/pull/2397)) [`056135`](https://github.com/reearth/reearth-flow/commit/056135)
- Audit the geometry extractor actions ([#2395](https://github.com/reearth/reearth-flow/pull/2395)) [`165c0d`](https://github.com/reearth/reearth-flow/commit/165c0d)
- Action audit and base_actions adjustment ([#2394](https://github.com/reearth/reearth-flow/pull/2394)) [`c671e4`](https://github.com/reearth/reearth-flow/commit/c671e4)
- Apply action standard to four reader actions ([#2365](https://github.com/reearth/reearth-flow/pull/2365)) [`b29348`](https://github.com/reearth/reearth-flow/commit/b29348)
- Apply action standard to Geometry B actions ([#2315](https://github.com/reearth/reearth-flow/pull/2315)) [`e755da`](https://github.com/reearth/reearth-flow/commit/e755da)
- Apply action standard to Geometry A actions ([#2317](https://github.com/reearth/reearth-flow/pull/2317)) [`5d86da`](https://github.com/reearth/reearth-flow/commit/5d86da)
- Apply action standard to Feature, File and Transform groups ([#2297](https://github.com/reearth/reearth-flow/pull/2297)) [`0bf90f`](https://github.com/reearth/reearth-flow/commit/0bf90f)

#### Miscellaneous Tasks

- New geometry new-geometry for UI migration ([#2343](https://github.com/reearth/reearth-flow/pull/2343)) [`cd4cf4`](https://github.com/reearth/reearth-flow/commit/cd4cf4)
- Unit tests ci for new geometry ([#2300](https://github.com/reearth/reearth-flow/pull/2300)) [`75e33b`](https://github.com/reearth/reearth-flow/commit/75e33b)

### engine,api

#### 🚀 Features

- Persist run diagnostics to GCS with the job artifacts ([#2429](https://github.com/reearth/reearth-flow/pull/2429)) [`294439`](https://github.com/reearth/reearth-flow/commit/294439)
- Revise the action standard, expose 23 hidden actions ([#2373](https://github.com/reearth/reearth-flow/pull/2373)) [`ead8e7`](https://github.com/reearth/reearth-flow/commit/ead8e7)

### engine,ui

#### 🚀 Features

- Rename FlowExpr &#x60;env&#x60; to &#x60;variables&#x60; ([#2351](https://github.com/reearth/reearth-flow/pull/2351)) [`fce65f`](https://github.com/reearth/reearth-flow/commit/fce65f)

### subscriber

#### 🚀 Features

- Dual-write job log streams and node status hash to redis ([#2390](https://github.com/reearth/reearth-flow/pull/2390)) [`3aabc9`](https://github.com/reearth/reearth-flow/commit/3aabc9)

#### 🔧 Bug Fixes

- Nack node event on node execution save failure ([#2378](https://github.com/reearth/reearth-flow/pull/2378)) [`1c3d56`](https://github.com/reearth/reearth-flow/commit/1c3d56)

### ui

#### 🚀 Features

- Validate WGS84 coordinates and handle unsupported CRS in GeoJson and CityGML features [FLOW-DEV-230] ([#2302](https://github.com/reearth/reearth-flow/pull/2302)) [`43d373`](https://github.com/reearth/reearth-flow/commit/43d373)
- Add roles &amp; permissions enforcement in workspaces and editor [FLOW-DEV-75] ([#2090](https://github.com/reearth/reearth-flow/pull/2090)) [`969657`](https://github.com/reearth/reearth-flow/commit/969657)
- Persist Custom Workflow Variables For Users Until Clearing&#x2F;Starting Debug Run [FLOW-DEV-227] ([#2266](https://github.com/reearth/reearth-flow/pull/2266)) [`a1fafd`](https://github.com/reearth/reearth-flow/commit/a1fafd)
- Add loading bar for larger asset uploads [FLOW-DEV-236] ([#2367](https://github.com/reearth/reearth-flow/pull/2367)) [`3ae2c9`](https://github.com/reearth/reearth-flow/commit/3ae2c9)
- Add New Geometry JSONL Intermediate Data [FLOW-DEV-174] ([#2352](https://github.com/reearth/reearth-flow/pull/2352)) [`2de10f`](https://github.com/reearth/reearth-flow/commit/2de10f)

#### 🔧 Bug Fixes

- Invalidate stale members page when mutation fires [FLOW-DEV-245] ([#2450](https://github.com/reearth/reearth-flow/pull/2450)) [`a99a9d`](https://github.com/reearth/reearth-flow/commit/a99a9d)
- Enhance context menu data handling for selected nodes when selected via cmd&#x2F;ctrl ([#2451](https://github.com/reearth/reearth-flow/pull/2451)) [`9e07a5`](https://github.com/reearth/reearth-flow/commit/9e07a5)
- NormalizeParams for empty strings to prevent workflow crashing [FLOW-DEV-231] ([#2309](https://github.com/reearth/reearth-flow/pull/2309)) [`211fe2`](https://github.com/reearth/reearth-flow/commit/211fe2)
- Add cesium support for updated migrated citygml [FLOW-DEV-235] ([#2363](https://github.com/reearth/reearth-flow/pull/2363)) [`3df156`](https://github.com/reearth/reearth-flow/commit/3df156)
- Autocomplete fix and Intermediate Data Viewable on Locked Projects [FLOW-DEV-233] ([#2340](https://github.com/reearth/reearth-flow/pull/2340)) [`40f586`](https://github.com/reearth/reearth-flow/commit/40f586)
- Sanitize non-finite node positions to prevent canvas crash on open ([#2304](https://github.com/reearth/reearth-flow/pull/2304)) [`5c48c5`](https://github.com/reearth/reearth-flow/commit/5c48c5)

#### 🧪 Testing

- Align e2e suite with renamed engine actions, ports, and form labels ([#2319](https://github.com/reearth/reearth-flow/pull/2319)) [`16ebc2`](https://github.com/reearth/reearth-flow/commit/16ebc2)

#### Miscellaneous Tasks

- Drop the unused node status and node execution documents ([#2419](https://github.com/reearth/reearth-flow/pull/2419)) [`bc403d`](https://github.com/reearth/reearth-flow/commit/bc403d)

### ui, api

#### 🚀 Features

- Snapshot-backed version history with preview and restore ([#2358](https://github.com/reearth/reearth-flow/pull/2358)) [`4393cf`](https://github.com/reearth/reearth-flow/commit/4393cf)

### websocket-go

#### 🔧 Bug Fixes

- Refuse to serve a partially-decoded doc_v2 ([#2416](https://github.com/reearth/reearth-flow/pull/2416)) [`ddfe4b`](https://github.com/reearth/reearth-flow/commit/ddfe4b)

#### 🧪 Testing

- Guard nested position map through gcs store&#x2F;load ([#2305](https://github.com/reearth/reearth-flow/pull/2305)) [`9ae906`](https://github.com/reearth/reearth-flow/commit/9ae906)

#### Miscellaneous Tasks

- Bump ygo to v1.49.1 ([#2415](https://github.com/reearth/reearth-flow/pull/2415)) [`0eff84`](https://github.com/reearth/reearth-flow/commit/0eff84)
- Bump grpc (GO-2026-6061) and ygo to v1.39.0 ([#2313](https://github.com/reearth/reearth-flow/pull/2313)) [`5ccca1`](https://github.com/reearth/reearth-flow/commit/5ccca1)

### 

#### 🚀 Features

- Bufferer in new geometry ([#2370](https://github.com/reearth/reearth-flow/pull/2370)) [`754b13`](https://github.com/reearth/reearth-flow/commit/754b13)

## 0.1.0-alpha.29 - 2026-07-28

### Misc

#### 🚀 Features

- BoundsExtractor behind new-geometry ([#2295](https://github.com/reearth/reearth-flow/pull/2295)) [`90418b`](https://github.com/reearth/reearth-flow/commit/90418b)
- Reprojection bug fix and action migration for new geometry ([#2286](https://github.com/reearth/reearth-flow/pull/2286)) [`ce41dc`](https://github.com/reearth/reearth-flow/commit/ce41dc)

#### ✨ Refactor

- Serve base action schema for English and drop redundant en overlay ([#2284](https://github.com/reearth/reearth-flow/pull/2284)) [`529879`](https://github.com/reearth/reearth-flow/commit/529879)

#### Miscellaneous Tasks

- Add CODEOWNERS for websocket-go directory [`8331c1`](https://github.com/reearth/reearth-flow/commit/8331c1)

### api

#### 🔧 Bug Fixes

- Preserve parameter order in Action by using json.RawMessage ([#2298](https://github.com/reearth/reearth-flow/pull/2298)) [`eaa8bc`](https://github.com/reearth/reearth-flow/commit/eaa8bc)

### engine

#### 🚀 Features

- Read glTF geometry + appearances into new-geometry and render via 3D Tiles ([#2287](https://github.com/reearth/reearth-flow/pull/2287)) [`2e7125`](https://github.com/reearth/reearth-flow/commit/2e7125)
- KTX2 support for cesium writer ([#2285](https://github.com/reearth/reearth-flow/pull/2285)) [`2acabd`](https://github.com/reearth/reearth-flow/commit/2acabd)
- Geometry Splitter in new-geometry ([#2292](https://github.com/reearth/reearth-flow/pull/2292)) [`23e95c`](https://github.com/reearth/reearth-flow/commit/23e95c)
- Polish Output action suite (descriptions, params, tags) ([#2279](https://github.com/reearth/reearth-flow/pull/2279)) [`7a0eea`](https://github.com/reearth/reearth-flow/commit/7a0eea)
- Migrate GeoPackage Reader to new geometry behind feature flag ([#2255](https://github.com/reearth/reearth-flow/pull/2255)) [`1320b6`](https://github.com/reearth/reearth-flow/commit/1320b6)
- Implement fixed-size atlas and multi-page planner in atlas packer ([#2275](https://github.com/reearth/reearth-flow/pull/2275)) [`e17248`](https://github.com/reearth/reearth-flow/commit/e17248)

#### ✨ Refactor

- Apply action standard to Attribute group (part 2: manager, renamer, null-mapper, statistics) ([#2291](https://github.com/reearth/reearth-flow/pull/2291)) [`6a7c46`](https://github.com/reearth/reearth-flow/commit/6a7c46)
- Apply action standard to Attribute group (part 1: aggregation &amp; mapping) ([#2289](https://github.com/reearth/reearth-flow/pull/2289)) [`6d63e1`](https://github.com/reearth/reearth-flow/commit/6d63e1)
- Apply action standard to Input group ([#2280](https://github.com/reearth/reearth-flow/pull/2280)) [`de1748`](https://github.com/reearth/reearth-flow/commit/de1748)

### websocket-go

#### 🚀 Features

- Enable SlowPeerResync by default ([#2281](https://github.com/reearth/reearth-flow/pull/2281)) [`faa457`](https://github.com/reearth/reearth-flow/commit/faa457)

#### Miscellaneous Tasks

- Bump ygo to v1.37.0 ([#2288](https://github.com/reearth/reearth-flow/pull/2288)) [`ca6f46`](https://github.com/reearth/reearth-flow/commit/ca6f46)
- Bump ygo to v1.36.0 ([#2283](https://github.com/reearth/reearth-flow/pull/2283)) [`f2adeb`](https://github.com/reearth/reearth-flow/commit/f2adeb)

### 

#### 🚀 Features

- BoundsExtractor behind new-geometry ([#2295](https://github.com/reearth/reearth-flow/pull/2295)) [`90418b`](https://github.com/reearth/reearth-flow/commit/90418b)
- Reprojection bug fix and action migration for new geometry ([#2286](https://github.com/reearth/reearth-flow/pull/2286)) [`ce41dc`](https://github.com/reearth/reearth-flow/commit/ce41dc)

#### ✨ Refactor

- Serve base action schema for English and drop redundant en overlay ([#2284](https://github.com/reearth/reearth-flow/pull/2284)) [`529879`](https://github.com/reearth/reearth-flow/commit/529879)

#### Miscellaneous Tasks

- Add CODEOWNERS for websocket-go directory [`8331c1`](https://github.com/reearth/reearth-flow/commit/8331c1)

## 0.1.0-alpha.28 - 2026-07-22

### Web

#### 🧪 Testing

- Record video for manually created e2e session contexts ([#2243](https://github.com/reearth/reearth-flow/pull/2243)) [`a45fbc`](https://github.com/reearth/reearth-flow/commit/a45fbc)

### Misc

#### ✨ Refactor

- Rename base actions to space-separated title case ([#2240](https://github.com/reearth/reearth-flow/pull/2240)) [`978c84`](https://github.com/reearth/reearth-flow/commit/978c84)
- Rename default port to features ([#2236](https://github.com/reearth/reearth-flow/pull/2236)) [`e4cf4f`](https://github.com/reearth/reearth-flow/commit/e4cf4f)

#### 

- Typo ([#2242](https://github.com/reearth/reearth-flow/pull/2242)) [`992d3e`](https://github.com/reearth/reearth-flow/commit/992d3e)

### engine

#### 🚀 Features

- Geometric validation for new geometry ([#2276](https://github.com/reearth/reearth-flow/pull/2276)) [`f01ad3`](https://github.com/reearth/reearth-flow/commit/f01ad3)
- 3D predicates for new geometry ([#2263](https://github.com/reearth/reearth-flow/pull/2263)) [`5335a4`](https://github.com/reearth/reearth-flow/commit/5335a4)
- 2D predicates and ovelay for new geometry ([#2261](https://github.com/reearth/reearth-flow/pull/2261)) [`feef02`](https://github.com/reearth/reearth-flow/commit/feef02)
- New cesium writer appearance, flip uv convention, and lod handling ([#2264](https://github.com/reearth/reearth-flow/pull/2264)) [`cef933`](https://github.com/reearth/reearth-flow/commit/cef933)
- Draco compression for the new cesium writer ([#2256](https://github.com/reearth/reearth-flow/pull/2256)) [`0a37c5`](https://github.com/reearth/reearth-flow/commit/0a37c5)
- Add GeoJSON error geometry output to plateau6 bldg checks ([#2259](https://github.com/reearth/reearth-flow/pull/2259)) [`8e5404`](https://github.com/reearth/reearth-flow/commit/8e5404)
- New geometry winding ([#2258](https://github.com/reearth/reearth-flow/pull/2258)) [`f6eed2`](https://github.com/reearth/reearth-flow/commit/f6eed2)
- Migrate GeoJSON Reader to new geometry behind feature flag ([#2254](https://github.com/reearth/reearth-flow/pull/2254)) [`139aca`](https://github.com/reearth/reearth-flow/commit/139aca)
- File-level srsName&#x2F;EPSG implementation in new CityGML reader and cesium writer ([#2246](https://github.com/reearth/reearth-flow/pull/2246)) [`d49f87`](https://github.com/reearth/reearth-flow/commit/d49f87)
- Add FeatureGeoJsonWriter processor and fix Point GeoJSON output ([#2247](https://github.com/reearth/reearth-flow/pull/2247)) [`49770a`](https://github.com/reearth/reearth-flow/commit/49770a)
- Cesium writer using new geometry and impilcit tiling ([#2229](https://github.com/reearth/reearth-flow/pull/2229)) [`1dfc70`](https://github.com/reearth/reearth-flow/commit/1dfc70)
- Citygml reader app for new geometry path ([#2239](https://github.com/reearth/reearth-flow/pull/2239)) [`8dc196`](https://github.com/reearth/reearth-flow/commit/8dc196)
- Validations for new geometry ([#2238](https://github.com/reearth/reearth-flow/pull/2238)) [`47d4c4`](https://github.com/reearth/reearth-flow/commit/47d4c4)
- Add PLATEAU 6 building (02-bldg) quality checks ([#2231](https://github.com/reearth/reearth-flow/pull/2231)) [`ba53a9`](https://github.com/reearth/reearth-flow/commit/ba53a9)

#### 🔧 Bug Fixes

- Modification to new geom ([#2230](https://github.com/reearth/reearth-flow/pull/2230)) [`296836`](https://github.com/reearth/reearth-flow/commit/296836)

#### ✨ Refactor

- Rename hidden action names to space-separated title case ([#2272](https://github.com/reearth/reearth-flow/pull/2272)) [`eff697`](https://github.com/reearth/reearth-flow/commit/eff697)
- Improve Filter action descriptions, params, ports, and tags ([#2251](https://github.com/reearth/reearth-flow/pull/2251)) [`1ae7b3`](https://github.com/reearth/reearth-flow/commit/1ae7b3)
- Improve Merge group actions per action standard ([#2250](https://github.com/reearth/reearth-flow/pull/2250)) [`0b2c3c`](https://github.com/reearth/reearth-flow/commit/0b2c3c)
- Debug action batch — descriptions, params, ports, tags ([#2249](https://github.com/reearth/reearth-flow/pull/2249)) [`2fac94`](https://github.com/reearth/reearth-flow/commit/2fac94)

#### Miscellaneous Tasks

- Draco-oxide version update ([#2248](https://github.com/reearth/reearth-flow/pull/2248)) [`fc1409`](https://github.com/reearth/reearth-flow/commit/fc1409)
- Enable schemars preserve_order for declaration-ordered action parameters ([#2234](https://github.com/reearth/reearth-flow/pull/2234)) [`9f7244`](https://github.com/reearth/reearth-flow/commit/9f7244)

### ui

#### 🚀 Features

- Allow for deployments and sharing when project is locked ([#2278](https://github.com/reearth/reearth-flow/pull/2278)) [`7be2d1`](https://github.com/reearth/reearth-flow/commit/7be2d1)
- Migrate to Re:earth Terrain and Sentinel [FLOW-DEV-210] ([#2206](https://github.com/reearth/reearth-flow/pull/2206)) [`e93219`](https://github.com/reearth/reearth-flow/commit/e93219)
- Default to Features Ports Migrator and Update Action Params Migrator [FLOW-DEV-224] ([#2244](https://github.com/reearth/reearth-flow/pull/2244)) [`9d7f5e`](https://github.com/reearth/reearth-flow/commit/9d7f5e)

#### 🔧 Bug Fixes

- Remove isLocked checks from ActionBar and DebugActionBar; update job completion status handling in hooks and JobsManager ([#2233](https://github.com/reearth/reearth-flow/pull/2233)) [`5b87ad`](https://github.com/reearth/reearth-flow/commit/5b87ad)
- Generate multi-file allure report ([#2253](https://github.com/reearth/reearth-flow/pull/2253)) [`1bd7bf`](https://github.com/reearth/reearth-flow/commit/1bd7bf)
- Revert radix packages ([#2237](https://github.com/reearth/reearth-flow/pull/2237)) [`448f51`](https://github.com/reearth/reearth-flow/commit/448f51)

#### Miscellaneous Tasks

- Remove legacy migration steps [FLOW-DEV-228] ([#2274](https://github.com/reearth/reearth-flow/pull/2274)) [`b29671`](https://github.com/reearth/reearth-flow/commit/b29671)
- Check FlowExpr ui against Engine spec docs [FLOW-DEV-226] ([#2257](https://github.com/reearth/reearth-flow/pull/2257)) [`15b625`](https://github.com/reearth/reearth-flow/commit/15b625)
- Remove Radix Dependencies and Refactor Shadcn components for Base UI [FLOW-DEV-222] ([#2241](https://github.com/reearth/reearth-flow/pull/2241)) [`a6e9db`](https://github.com/reearth/reearth-flow/commit/a6e9db)

### websocket-go

#### 🔧 Bug Fixes

- Bump ygo to v1.30.1 to fix nested-parent decode + merge data loss ([#2235](https://github.com/reearth/reearth-flow/pull/2235)) [`1219e3`](https://github.com/reearth/reearth-flow/commit/1219e3)
- Set GOWORK&#x3D;off in the Go deploy build job ([#2232](https://github.com/reearth/reearth-flow/pull/2232)) [`8f3102`](https://github.com/reearth/reearth-flow/commit/8f3102)

#### Miscellaneous Tasks

- Bump golang.org&#x2F;x&#x2F;text to v0.40.0 (GO-2026-5970) ([#2282](https://github.com/reearth/reearth-flow/pull/2282)) [`ae68b7`](https://github.com/reearth/reearth-flow/commit/ae68b7)
- Bump ygo to v1.35.0 ([#2269](https://github.com/reearth/reearth-flow/pull/2269)) [`22f84d`](https://github.com/reearth/reearth-flow/commit/22f84d)
- Bump ygo to v1.34.0 ([#2267](https://github.com/reearth/reearth-flow/pull/2267)) [`059800`](https://github.com/reearth/reearth-flow/commit/059800)

### 

#### ✨ Refactor

- Rename base actions to space-separated title case ([#2240](https://github.com/reearth/reearth-flow/pull/2240)) [`978c84`](https://github.com/reearth/reearth-flow/commit/978c84)
- Rename default port to features ([#2236](https://github.com/reearth/reearth-flow/pull/2236)) [`e4cf4f`](https://github.com/reearth/reearth-flow/commit/e4cf4f)

#### 

- Typo ([#2242](https://github.com/reearth/reearth-flow/pull/2242)) [`992d3e`](https://github.com/reearth/reearth-flow/commit/992d3e)

## 0.1.0-alpha.27 - 2026-07-07

### Misc


### engine

#### 🚀 Features

- New geometry path for citygml ([#2226](https://github.com/reearth/reearth-flow/pull/2226)) [`b74f6e`](https://github.com/reearth/reearth-flow/commit/b74f6e)
- New CityGML2 reader tested with partially migrated PLATEAU4 workflows ([#2217](https://github.com/reearth/reearth-flow/pull/2217)) [`a3610f`](https://github.com/reearth/reearth-flow/commit/a3610f)

#### Miscellaneous Tasks

- Add Action Standard and quality check first batch ([#2118](https://github.com/reearth/reearth-flow/pull/2118)) [`94b0f2`](https://github.com/reearth/reearth-flow/commit/94b0f2)

### ui

#### 🚀 Features

- Debug Run Caching [FLOW-DEV-165] ([#2136](https://github.com/reearth/reearth-flow/pull/2136)) [`a1c1ab`](https://github.com/reearth/reearth-flow/commit/a1c1ab)

### websocket-go

#### 🚀 Features

- Go Y-WebSocket server on ygo (replaces Rust websocket) ([#2148](https://github.com/reearth/reearth-flow/pull/2148)) [`0e4029`](https://github.com/reearth/reearth-flow/commit/0e4029)

###

## 0.1.0-alpha.26 - 2026-07-02

### Server

#### 🚀 Features

- PostgreSQL backend (Atlas + sqlc + pgxx Transactor) ([#2185](https://github.com/reearth/reearth-flow/pull/2185)) [`d10ad0`](https://github.com/reearth/reearth-flow/commit/d10ad0)

### api

#### 🔧 Bug Fixes

- Add CORS skipper for trigger routes to manage permissive policy ([#2221](https://github.com/reearth/reearth-flow/pull/2221)) [`984969`](https://github.com/reearth/reearth-flow/commit/984969)
- Add CORS middleware to trigger endpoints for public access ([#2218](https://github.com/reearth/reearth-flow/pull/2218)) [`8d05f1`](https://github.com/reearth/reearth-flow/commit/8d05f1)

### ui

#### 🔧 Bug Fixes

- Revert dropdown package version due to click issue ([#2220](https://github.com/reearth/reearth-flow/pull/2220)) [`d8b05d`](https://github.com/reearth/reearth-flow/commit/d8b05d)

## 0.1.0-alpha.25 - 2026-07-01

### engine

#### 🚀 Features

- Coordinate reprojection for new geometry ([#2212](https://github.com/reearth/reearth-flow/pull/2212)) [`3c7c3f`](https://github.com/reearth/reearth-flow/commit/3c7c3f)

#### 📖 Documentation

- FlowExpr specification for math and regex modules ([#2208](https://github.com/reearth/reearth-flow/pull/2208)) [`76150f`](https://github.com/reearth/reearth-flow/commit/76150f)

### ui

#### 🔧 Bug Fixes

- Refactor previewSchema to save status to nodeMetaData [FLOW-DEV-211] ([#2213](https://github.com/reearth/reearth-flow/pull/2213)) [`e0a839`](https://github.com/reearth/reearth-flow/commit/e0a839)
- Enhance FlowExprEditorDialog to conditionally display workflow variables [FLOW-DEV-212] ([#2216](https://github.com/reearth/reearth-flow/pull/2216)) [`6d8461`](https://github.com/reearth/reearth-flow/commit/6d8461)

## 0.1.0-alpha.24 - 2026-06-30

### Web

#### 🧪 Testing

- Add cafe e2e and fix&#x2F;harden the e2e suite ([#2203](https://github.com/reearth/reearth-flow/pull/2203)) [`0330d5`](https://github.com/reearth/reearth-flow/commit/0330d5)

### engine

#### 🚀 Features

- Bouding box generation and triangulation ([#2210](https://github.com/reearth/reearth-flow/pull/2210)) [`2fb4e2`](https://github.com/reearth/reearth-flow/commit/2fb4e2)
- Appearance setters for the new geometry ([#2204](https://github.com/reearth/reearth-flow/pull/2204)) [`55e2c6`](https://github.com/reearth/reearth-flow/commit/55e2c6)
- New geometry constructors ([#2198](https://github.com/reearth/reearth-flow/pull/2198)) [`7494ed`](https://github.com/reearth/reearth-flow/commit/7494ed)

#### 📖 Documentation

- FlowExpr specification for builtin types ([#2207](https://github.com/reearth/reearth-flow/pull/2207)) [`4d0e50`](https://github.com/reearth/reearth-flow/commit/4d0e50)
- FlowExpr update and base language definition ([#2194](https://github.com/reearth/reearth-flow/pull/2194)) [`1a09bb`](https://github.com/reearth/reearth-flow/commit/1a09bb)

### ui

#### 🚀 Features

- Reader Schema Preview to Allow Feature Attributes [FLOW-DEV-53] ([#2199](https://github.com/reearth/reearth-flow/pull/2199)) [`ca1f6a`](https://github.com/reearth/reearth-flow/commit/ca1f6a)

#### 🔧 Bug Fixes

- Handle authentication errors and improve loading state management [FLOW-DEV-206] ([#2209](https://github.com/reearth/reearth-flow/pull/2209)) [`5ae7fa`](https://github.com/reearth/reearth-flow/commit/5ae7fa)
- Check for duplicate port names and refresh node [FLOW-DEV-209] ([#2200](https://github.com/reearth/reearth-flow/pull/2200)) [`423ad2`](https://github.com/reearth/reearth-flow/commit/423ad2)

#### Miscellaneous Tasks

- June 2026 Dependency Updates [FLOW-DEV-162] ([#2128](https://github.com/reearth/reearth-flow/pull/2128)) [`f4384f`](https://github.com/reearth/reearth-flow/commit/f4384f)
- Remove Rhai Expression support and related code [FLOW-DEV-199] ([#2201](https://github.com/reearth/reearth-flow/pull/2201)) [`725f08`](https://github.com/reearth/reearth-flow/commit/725f08)

## 0.1.0-alpha.23 - 2026-06-23

### Web

#### 🧪 Testing

- Add school-to-parks spatial-filter e2e ([#2184](https://github.com/reearth/reearth-flow/pull/2184)) [`4e71a1`](https://github.com/reearth/reearth-flow/commit/4e71a1)

### Server

#### 🚀 Features

- PreviewSchema mutation (Preview Schema) ([#2165](https://github.com/reearth/reearth-flow/pull/2165)) [`6c3330`](https://github.com/reearth/reearth-flow/commit/6c3330)

#### Miscellaneous Tasks

- Bump Go to 1.26.2 + reearthx (Transactor&#x2F;pgx release) ([#2176](https://github.com/reearth/reearth-flow/pull/2176)) [`2392db`](https://github.com/reearth/reearth-flow/commit/2392db)

### api

#### 🚀 Features

- Per-environment, branch-matched actions schema from GCS bucket ([#2196](https://github.com/reearth/reearth-flow/pull/2196)) [`2b5282`](https://github.com/reearth/reearth-flow/commit/2b5282)

#### 🔧 Bug Fixes

- Authorize permission checks by workspace role ([#2186](https://github.com/reearth/reearth-flow/pull/2186)) [`061127`](https://github.com/reearth/reearth-flow/commit/061127)

### ci

#### Miscellaneous Tasks

- Remove redundant Flow Cerbos policy deploy workflow ([#2192](https://github.com/reearth/reearth-flow/pull/2192)) [`1a0f79`](https://github.com/reearth/reearth-flow/commit/1a0f79)

### ci&#x2F;oss

#### 🔧 Bug Fixes

- Isolate actions-schema upload into its own job ([#2197](https://github.com/reearth/reearth-flow/pull/2197)) [`4eb7be`](https://github.com/reearth/reearth-flow/commit/4eb7be)

### engine

#### 🚀 Features

- Introducing new geometry types ([#2174](https://github.com/reearth/reearth-flow/pull/2174)) [`730400`](https://github.com/reearth/reearth-flow/commit/730400)
- Relocating attribute definitions from types to common ([#2182](https://github.com/reearth/reearth-flow/pull/2182)) [`fda8d6`](https://github.com/reearth/reearth-flow/commit/fda8d6)

#### 🔧 Bug Fixes

- Normalize MVT winding instead of filtering ([#2178](https://github.com/reearth/reearth-flow/pull/2178)) [`b9f124`](https://github.com/reearth/reearth-flow/commit/b9f124)
- Iterative DAG traversal to prevent stack overflow on long workflows ([#2173](https://github.com/reearth/reearth-flow/pull/2173)) [`552fdf`](https://github.com/reearth/reearth-flow/commit/552fdf)

#### ✨ Refactor

- Remove Rhai, unused workflows, and plateau-gis-quality-checker ([#2089](https://github.com/reearth/reearth-flow/pull/2089)) [`1fc5cf`](https://github.com/reearth/reearth-flow/commit/1fc5cf)
- Migration all remaining actions to FlowExpr ([#2169](https://github.com/reearth/reearth-flow/pull/2169)) [`c9ed25`](https://github.com/reearth/reearth-flow/commit/c9ed25)
- Migrate statistics calculator and remove rhai caller ([#2162](https://github.com/reearth/reearth-flow/pull/2162)) [`5cbe73`](https://github.com/reearth/reearth-flow/commit/5cbe73)

#### Miscellaneous Tasks

- Further improvements on CI ([#2172](https://github.com/reearth/reearth-flow/pull/2172)) [`96e81a`](https://github.com/reearth/reearth-flow/commit/96e81a)
- Introducing the geometry migration feature ([#2167](https://github.com/reearth/reearth-flow/pull/2167)) [`fcc288`](https://github.com/reearth/reearth-flow/commit/fcc288)

### ui

#### 🚀 Features

- Implement RawJsonViewer component and update FeatureDetails Overlay for raw JSON viewing [FLOW-DEV-166] ([#2163](https://github.com/reearth/reearth-flow/pull/2163)) [`471c0e`](https://github.com/reearth/reearth-flow/commit/471c0e)

#### 🔧 Bug Fixes

- Refactor click handling to use single and double click events for intermediate data selection [FLOW-DEV-200] ([#2188](https://github.com/reearth/reearth-flow/pull/2188)) [`4dfcd3`](https://github.com/reearth/reearth-flow/commit/4dfcd3)
- Integrate schema utilities for default form state handling and prevent input deletion on enter key down ([#2187](https://github.com/reearth/reearth-flow/pull/2187)) [`8a4800`](https://github.com/reearth/reearth-flow/commit/8a4800)
- Remove isConnectable prop from CustomHandle component ([#2191](https://github.com/reearth/reearth-flow/pull/2191)) [`e9b450`](https://github.com/reearth/reearth-flow/commit/e9b450)
- Implement clampEntityToGround function for better geometry handling ([#2177](https://github.com/reearth/reearth-flow/pull/2177)) [`ec601a`](https://github.com/reearth/reearth-flow/commit/ec601a)
- Revert clampToGround ([#2179](https://github.com/reearth/reearth-flow/pull/2179)) [`57ee5f`](https://github.com/reearth/reearth-flow/commit/57ee5f)
- Clamp to ground geojson ([#2171](https://github.com/reearth/reearth-flow/pull/2171)) [`bd7949`](https://github.com/reearth/reearth-flow/commit/bd7949)
- Add functionality to omit empty-valued params in convertNodes ([#2170](https://github.com/reearth/reearth-flow/pull/2170)) [`e0d73a`](https://github.com/reearth/reearth-flow/commit/e0d73a)

### websocket

#### 🔧 Bug Fixes

- Bound doc-load and harden cleanup to stop 504 project-open hang ([#2195](https://github.com/reearth/reearth-flow/pull/2195)) [`8f2f81`](https://github.com/reearth/reearth-flow/commit/8f2f81)

### worker

#### 🚀 Features

- Probe-schema subcommand + &#x2F;probe-schema route ([#2168](https://github.com/reearth/reearth-flow/pull/2168)) [`9a79ff`](https://github.com/reearth/reearth-flow/commit/9a79ff)

#### 🔧 Bug Fixes

- Publish JobCompleteEvent from probe-schema so preview jobs finalize ([#2190](https://github.com/reearth/reearth-flow/pull/2190)) [`027b1e`](https://github.com/reearth/reearth-flow/commit/027b1e)
- Write probe-schema report via async put (GCS has no blocking_write) ([#2180](https://github.com/reearth/reearth-flow/pull/2180)) [`c98835`](https://github.com/reearth/reearth-flow/commit/c98835)

## 0.1.0-alpha.22 - 2026-06-16

### Web

#### 🧪 Testing

- Add e2e test for PLATEAU CityGML to GeoJSON pipeline ([#2154](https://github.com/reearth/reearth-flow/pull/2154)) [`bbfc42`](https://github.com/reearth/reearth-flow/commit/bbfc42)

### engine

#### 🚀 Features

- Expose per-node attribute schemas via &[#39](https://github.com/reearth/reearth-flow/pull/39);probe-schema&[#39](https://github.com/reearth/reearth-flow/pull/39); command ([#2134](https://github.com/reearth/reearth-flow/pull/2134)) [`118e73`](https://github.com/reearth/reearth-flow/commit/118e73)
- Add 01-02-common quality check for plateau6 ([#2159](https://github.com/reearth/reearth-flow/pull/2159)) [`fdbd25`](https://github.com/reearth/reearth-flow/commit/fdbd25)

#### 🔧 Bug Fixes

- Fix cross-device file moving ([#1534](https://github.com/reearth/reearth-flow/pull/1534)) [`c95ada`](https://github.com/reearth/reearth-flow/commit/c95ada)

#### ⚡️ Performance

- Cut CI from ~32m to ~5m (drop executor sleeps, fix XSD fetch herd, parallelize CI) ([#2147](https://github.com/reearth/reearth-flow/pull/2147)) [`72b7ad`](https://github.com/reearth/reearth-flow/commit/72b7ad)

#### ✨ Refactor

- Code language allowlist in schema definition ([#2126](https://github.com/reearth/reearth-flow/pull/2126)) [`7b0d58`](https://github.com/reearth/reearth-flow/commit/7b0d58)
- Migrate all readers to FlowExpr ([#2153](https://github.com/reearth/reearth-flow/pull/2153)) [`a55446`](https://github.com/reearth/reearth-flow/commit/a55446)
- Migrate all writers to FlowExpr ([#2142](https://github.com/reearth/reearth-flow/pull/2142)) [`10f148`](https://github.com/reearth/reearth-flow/commit/10f148)

### ui

#### 🚀 Features

- Add search input for feature details [FLOW-DEV-176] ([#2161](https://github.com/reearth/reearth-flow/pull/2161)) [`ede87e`](https://github.com/reearth/reearth-flow/commit/ede87e)

#### 🔧 Bug Fixes

- Update default order by to &[#39](https://github.com/reearth/reearth-flow/pull/39);UpdatedAt&[#39](https://github.com/reearth/reearth-flow/pull/39); in useProjectPagination hook ([#2166](https://github.com/reearth/reearth-flow/pull/2166)) [`2ecf24`](https://github.com/reearth/reearth-flow/commit/2ecf24)
- Adjust ResizableHandle height and simplify class names in DebugPanel ([#2157](https://github.com/reearth/reearth-flow/pull/2157)) [`478b1b`](https://github.com/reearth/reearth-flow/commit/478b1b)
- Prevent backspace deletion for nodes&#x2F;edges when project is locked ([#2152](https://github.com/reearth/reearth-flow/pull/2152)) [`447a73`](https://github.com/reearth/reearth-flow/commit/447a73)

#### Miscellaneous Tasks

- Refactor and create shared usePagination hook [FLOW-DEV-192] ([#2160](https://github.com/reearth/reearth-flow/pull/2160)) [`5f54f9`](https://github.com/reearth/reearth-flow/commit/5f54f9)
- Enhance FlowExpr handling with dynamic type support in FlowExprField and FlowExprEditorDialog [FLOW-DEV-193] ([#2164](https://github.com/reearth/reearth-flow/pull/2164)) [`34cf95`](https://github.com/reearth/reearth-flow/commit/34cf95)
- Remove creditContainer from defaultCesiumProps ([#2156](https://github.com/reearth/reearth-flow/pull/2156)) [`b7180a`](https://github.com/reearth/reearth-flow/commit/b7180a)

## 0.1.0-alpha.21 - 2026-06-10

### Web

#### 🧪 Testing

- Added e2e tests for CSV-to-GeoJSON, and UI-built workflows ([#2146](https://github.com/reearth/reearth-flow/pull/2146)) [`e288fb`](https://github.com/reearth/reearth-flow/commit/e288fb)

### ui

#### 🔧 Bug Fixes

- Update WysiwygWidget and NoteNode styles for better responsiveness [FLOW-DEV-188] ([#2150](https://github.com/reearth/reearth-flow/pull/2150)) [`072dbc`](https://github.com/reearth/reearth-flow/commit/072dbc)
- Various UI bug fixes and updates ([#2149](https://github.com/reearth/reearth-flow/pull/2149)) [`c1ddcd`](https://github.com/reearth/reearth-flow/commit/c1ddcd)

## 0.1.0-alpha.20 - 2026-06-09

### engine

#### ✨ Refactor

- Migrate &#x60;AttributeMapper&#x60; to FlowExpr ([#2131](https://github.com/reearth/reearth-flow/pull/2131)) [`dd95bb`](https://github.com/reearth/reearth-flow/commit/dd95bb)

### engine&#x2F;sink

#### 🚀 Features

- Require relative paths in sink output ([#2123](https://github.com/reearth/reearth-flow/pull/2123)) [`eda62a`](https://github.com/reearth/reearth-flow/commit/eda62a)

### ui

#### 🔧 Bug Fixes

- Add attributes to flowExpr system ([#2144](https://github.com/reearth/reearth-flow/pull/2144)) [`ee1deb`](https://github.com/reearth/reearth-flow/commit/ee1deb)

## 0.1.0-alpha.19 - 2026-06-05

### Web

#### 🧪 Testing

- Add e2e tests for deployment workflow ([#2127](https://github.com/reearth/reearth-flow/pull/2127)) [`9edf05`](https://github.com/reearth/reearth-flow/commit/9edf05)

### Misc

#### Miscellaneous Tasks

- Add Backstage catalog-info.yaml ([#2129](https://github.com/reearth/reearth-flow/pull/2129)) [`f18afa`](https://github.com/reearth/reearth-flow/commit/f18afa)

### engine

#### 🚀 Features

- Implement PLATEAU6 01-01-common quality-check workflow ([#2133](https://github.com/reearth/reearth-flow/pull/2133)) [`e24bec`](https://github.com/reearth/reearth-flow/commit/e24bec)
- Implement Regex in FlowExpr and migrate FeatureFilter ([#2122](https://github.com/reearth/reearth-flow/pull/2122)) [`f062a1`](https://github.com/reearth/reearth-flow/commit/f062a1)

### ui

#### 🚀 Features

- Add Action Tags into Action Picker Dialog [FLOW-DEV-153] ([#2120](https://github.com/reearth/reearth-flow/pull/2120)) [`86cdcf`](https://github.com/reearth/reearth-flow/commit/86cdcf)

#### 🔧 Bug Fixes

- Add onWorkflowAdd prop to Toolbox and OverlayUI components [FLOW-DEV-169] ([#2141](https://github.com/reearth/reearth-flow/pull/2141)) [`b8751b`](https://github.com/reearth/reearth-flow/commit/b8751b)
- Correct edge creation logic in paste handling [FLOW-DEV-167] ([#2140](https://github.com/reearth/reearth-flow/pull/2140)) [`4a6306`](https://github.com/reearth/reearth-flow/commit/4a6306)
- Prevent multiple debug run starts by using a ref to track state [FLOW-DEV-164] ([#2132](https://github.com/reearth/reearth-flow/pull/2132)) [`05f20f`](https://github.com/reearth/reearth-flow/commit/05f20f)
- Only show green edges for nodes that have intermediate data [FLOW-DEV-143] ([#2125](https://github.com/reearth/reearth-flow/pull/2125)) [`8b31f1`](https://github.com/reearth/reearth-flow/commit/8b31f1)
- Optimize refs and improve stability in Cesium visualizations [FLOW-DEV-163] ([#2130](https://github.com/reearth/reearth-flow/pull/2130)) [`a3d3d7`](https://github.com/reearth/reearth-flow/commit/a3d3d7)

#### ✨ Refactor

- Minor ui updates ([#2135](https://github.com/reearth/reearth-flow/pull/2135)) [`4cc895`](https://github.com/reearth/reearth-flow/commit/4cc895)

### worker


### 

#### Miscellaneous Tasks

- Add Backstage catalog-info.yaml ([#2129](https://github.com/reearth/reearth-flow/pull/2129)) [`f18afa`](https://github.com/reearth/reearth-flow/commit/f18afa)

## 0.1.0-alpha.18 - 2026-06-02

### engine

#### 🚀 Features

- Migrate AttributeManager to FlowExpr ([#2109](https://github.com/reearth/reearth-flow/pull/2109)) [`7ce0be`](https://github.com/reearth/reearth-flow/commit/7ce0be)

### engine&#x2F;api

#### ✨ Refactor

- Added hidden and tags to actions and improved categorization  [FLOW DEV 98] ([#2114](https://github.com/reearth/reearth-flow/pull/2114)) [`070257`](https://github.com/reearth/reearth-flow/commit/070257)

### engine&#x2F;sink

#### 🚀 Features

- Sandbox sink writes against per-job artifact directory ([#2108](https://github.com/reearth/reearth-flow/pull/2108)) [`7e6c45`](https://github.com/reearth/reearth-flow/commit/7e6c45)

### i18n

#### 🚀 Features

- Update action labels and add new categories for localization ([#2115](https://github.com/reearth/reearth-flow/pull/2115)) [`7e9d98`](https://github.com/reearth/reearth-flow/commit/7e9d98)

### ui

#### 🚀 Features

- Add FlowExpr syntax highlighter, validator, and constants [FLOW-DEV-55] ([#2116](https://github.com/reearth/reearth-flow/pull/2116)) [`08a73c`](https://github.com/reearth/reearth-flow/commit/08a73c)
- Add LayoutSubToolbar component with direction and checkbox to pick whether to apply to all workflows [FLOW-DEV-134] ([#2113](https://github.com/reearth/reearth-flow/pull/2113)) [`59f673`](https://github.com/reearth/reearth-flow/commit/59f673)

#### 🔧 Bug Fixes

- Enhance WorkflowVariablesDialog with ref-based state management and cleanup logic [FLOW-DEV-147] ([#2110](https://github.com/reearth/reearth-flow/pull/2110)) [`ce6d23`](https://github.com/reearth/reearth-flow/commit/ce6d23)
- Added missing expressions, fixed autocomplete keyboard shortcuts and translations [FLOW-DEV-161] ([#2121](https://github.com/reearth/reearth-flow/pull/2121)) [`da10c6`](https://github.com/reearth/reearth-flow/commit/da10c6)
- Simplify schema fingerprint computation by removing deep sorting [FLOW-DEV-148] ([#2111](https://github.com/reearth/reearth-flow/pull/2111)) [`c49d79`](https://github.com/reearth/reearth-flow/commit/c49d79)
- Enhance click handling for Port component with double-click support and prevent node selection on singleClick ([#2112](https://github.com/reearth/reearth-flow/pull/2112)) [`0be63d`](https://github.com/reearth/reearth-flow/commit/0be63d)

## 0.1.0-alpha.17 - 2026-05-26

### Web

#### 🧪 Testing

- Added e2e tests for editor canvas workflows ([#2106](https://github.com/reearth/reearth-flow/pull/2106)) [`fd6440`](https://github.com/reearth/reearth-flow/commit/fd6440)

### Misc

#### 

- Update CODEOWNERS for UI and server ownership ([#2096](https://github.com/reearth/reearth-flow/pull/2096)) [`5dba25`](https://github.com/reearth/reearth-flow/commit/5dba25)

### api

#### 🔧 Bug Fixes

- Finalize Cloud Run debug jobs via the monitoring loop ([#2107](https://github.com/reearth/reearth-flow/pull/2107)) [`8a4dc3`](https://github.com/reearth/reearth-flow/commit/8a4dc3)

### engine

#### 🚀 Features

- Migrate Cesium3DTilesWriter and MVTWriter to FlowExpr ([#2087](https://github.com/reearth/reearth-flow/pull/2087)) [`ca3917`](https://github.com/reearth/reearth-flow/commit/ca3917)
- Introducing the new expression language ([#2030](https://github.com/reearth/reearth-flow/pull/2030)) [`29a12e`](https://github.com/reearth/reearth-flow/commit/29a12e)

#### ⚡️ Performance

- Spill features to disk during finish() to prevent shutdown deadlocks ([#2049](https://github.com/reearth/reearth-flow/pull/2049)) [`59eae2`](https://github.com/reearth/reearth-flow/commit/59eae2)

### engine&#x2F;sink

#### ✨ Refactor

- Introduce SinkOutput abstraction ([#2102](https://github.com/reearth/reearth-flow/pull/2102)) [`0958be`](https://github.com/reearth/reearth-flow/commit/0958be)

### server,engine

#### 🚀 Features

- Debug runs via Cloud Run Service for fast cold start ([#2103](https://github.com/reearth/reearth-flow/pull/2103)) [`08f397`](https://github.com/reearth/reearth-flow/commit/08f397)

### ui

#### 🚀 Features

- Add node spacing actions and update keyboard shortcuts [FLOW-DEV-135] ([#2105](https://github.com/reearth/reearth-flow/pull/2105)) [`1d984d`](https://github.com/reearth/reearth-flow/commit/1d984d)
- Workflow Dialog Collaboration and Awareness [FLOW-DEV-131] ([#2097](https://github.com/reearth/reearth-flow/pull/2097)) [`24bfd1`](https://github.com/reearth/reearth-flow/commit/24bfd1)
- Add user focused element handling in various components [FLOW-DEV-133] ([#2101](https://github.com/reearth/reearth-flow/pull/2101)) [`a81879`](https://github.com/reearth/reearth-flow/commit/a81879)
- Action Params migrator for params editor [FLOW-DEV-127] ([#2091](https://github.com/reearth/reearth-flow/pull/2091)) [`5200c6`](https://github.com/reearth/reearth-flow/commit/5200c6)

#### 🔧 Bug Fixes

- Make grid view primary view for assets and add icons to asset list [FLOW-DEV-132] ([#2098](https://github.com/reearth/reearth-flow/pull/2098)) [`109655`](https://github.com/reearth/reearth-flow/commit/109655)

#### 🧪 Testing

- Add e2e tests for projects and import workflow ([#2100](https://github.com/reearth/reearth-flow/pull/2100)) [`c73a25`](https://github.com/reearth/reearth-flow/commit/c73a25)

#### Miscellaneous Tasks

- Remove deprecated dev:secure script [FLOW-DEV-136] ([#2099](https://github.com/reearth/reearth-flow/pull/2099)) [`d20b8b`](https://github.com/reearth/reearth-flow/commit/d20b8b)

### 

#### 

- Update CODEOWNERS for UI and server ownership ([#2096](https://github.com/reearth/reearth-flow/pull/2096)) [`5dba25`](https://github.com/reearth/reearth-flow/commit/5dba25)

## 0.1.0-alpha.16 - 2026-05-19

### Misc

#### 

- Set up Playwright test framework ([#2084](https://github.com/reearth/reearth-flow/pull/2084)) [`ca0362`](https://github.com/reearth/reearth-flow/commit/ca0362)

### job

#### 🔧 Bug Fixes

- Remove permission check from StartMonitoring method ([#2095](https://github.com/reearth/reearth-flow/pull/2095)) [`3938af`](https://github.com/reearth/reearth-flow/commit/3938af)

### trigger

#### 🔧 Bug Fixes

- Adjust permission check for API-driven triggers ([#2094](https://github.com/reearth/reearth-flow/pull/2094)) [`a5fbf4`](https://github.com/reearth/reearth-flow/commit/a5fbf4)

### ui

#### 🚀 Features

- Add new custom icons for asset file types [FLOW-DEV-99] ([#2088](https://github.com/reearth/reearth-flow/pull/2088)) [`30c820`](https://github.com/reearth/reearth-flow/commit/30c820)
- Enhance action filters with multi-select capabilities and improve NodePickerDialog layout [FLOW-DEV-97] ([#2079](https://github.com/reearth/reearth-flow/pull/2079)) [`fc883d`](https://github.com/reearth/reearth-flow/commit/fc883d)

#### 🔧 Bug Fixes

- Ran prettier to fix CI error ([#2086](https://github.com/reearth/reearth-flow/pull/2086)) [`684f82`](https://github.com/reearth/reearth-flow/commit/684f82)

#### Miscellaneous Tasks

- Tanstack packages update ([#2093](https://github.com/reearth/reearth-flow/pull/2093)) [`5dffb0`](https://github.com/reearth/reearth-flow/commit/5dffb0)
- Add secure development script for local environment [FLOW-DEV-126] ([#2080](https://github.com/reearth/reearth-flow/pull/2080)) [`c086d8`](https://github.com/reearth/reearth-flow/commit/c086d8)

### 

#### 

- Set up Playwright test framework ([#2084](https://github.com/reearth/reearth-flow/pull/2084)) [`ca0362`](https://github.com/reearth/reearth-flow/commit/ca0362)

## 0.1.0-alpha.15 - 2026-05-13

### Misc


### api

#### 🔧 Bug Fixes

- LoadActionsData to return ActionsData and handle unexpected status codes [FLOW DEV 84] ([#2068](https://github.com/reearth/reearth-flow/pull/2068)) [`bff9b8`](https://github.com/reearth/reearth-flow/commit/bff9b8)
- GCS setup issue [FLOW DEV 83] ([#2067](https://github.com/reearth/reearth-flow/pull/2067)) [`7bc176`](https://github.com/reearth/reearth-flow/commit/7bc176)

### engine

#### 🚀 Features

- CityGML 3.0 code resolution ([#2066](https://github.com/reearth/reearth-flow/pull/2066)) [`dcd69f`](https://github.com/reearth/reearth-flow/commit/dcd69f)

#### 🔧 Bug Fixes

- Order contract on input features are removed for some accumulating processors with group-by ([#2074](https://github.com/reearth/reearth-flow/pull/2074)) [`d43c68`](https://github.com/reearth/reearth-flow/commit/d43c68)
- Swap lat&#x2F;lon order in CityGML 3.0 reader and add ADE example ([#2076](https://github.com/reearth/reearth-flow/pull/2076)) [`9fc08b`](https://github.com/reearth/reearth-flow/commit/9fc08b)
- Action schemas not having working internationalization support [FLOW-DEV-72] ([#2043](https://github.com/reearth/reearth-flow/pull/2043)) [`394171`](https://github.com/reearth/reearth-flow/commit/394171)
- Reject absolute paths and missing base in expand_yaml_includes ([#2073](https://github.com/reearth/reearth-flow/pull/2073)) [`60cd25`](https://github.com/reearth/reearth-flow/commit/60cd25)
- Add comment to suppress false positive traversal risk report ([#2071](https://github.com/reearth/reearth-flow/pull/2071)) [`f5a876`](https://github.com/reearth/reearth-flow/commit/f5a876)

### release


### ui

#### 🚀 Features

- Action dialogue advanced filtering by category [FLOW-DEV-87] ([#2078](https://github.com/reearth/reearth-flow/pull/2078)) [`07f4e0`](https://github.com/reearth/reearth-flow/commit/07f4e0)

#### 🔧 Bug Fixes

- Update Port component to conditionally handle click events based on data availability ([#2082](https://github.com/reearth/reearth-flow/pull/2082)) [`c6de77`](https://github.com/reearth/reearth-flow/commit/c6de77)
- Intermediate data icon highlighted background and various ui fixes [FLOW-DEV-86] ([#2077](https://github.com/reearth/reearth-flow/pull/2077)) [`58cd31`](https://github.com/reearth/reearth-flow/commit/58cd31)

#### Miscellaneous Tasks

- May Dependencies Update [FLOW-DEV-85] ([#2072](https://github.com/reearth/reearth-flow/pull/2072)) [`c298bc`](https://github.com/reearth/reearth-flow/commit/c298bc)

###

## 0.1.0-alpha.14 - 2026-04-22

### api

#### 🚀 Features

- Add isLocked field to Project ([#2052](https://github.com/reearth/reearth-flow/pull/2052)) [`f0f8fa`](https://github.com/reearth/reearth-flow/commit/f0f8fa)

#### 🔧 Bug Fixes

- Improve job log monitoring and subscription notifications ([#2064](https://github.com/reearth/reearth-flow/pull/2064)) [`6505dc`](https://github.com/reearth/reearth-flow/commit/6505dc)
- Subscriptions failing due to unauthorization error ([#2061](https://github.com/reearth/reearth-flow/pull/2061)) [`f0937e`](https://github.com/reearth/reearth-flow/commit/f0937e)
- Enhance authInfo retrieval in checkPermission function ([#2058](https://github.com/reearth/reearth-flow/pull/2058)) [`a3c417`](https://github.com/reearth/reearth-flow/commit/a3c417)
- Some graphql operations not being permitted despite authentication [`447d3d`](https://github.com/reearth/reearth-flow/commit/447d3d)
- Return specific error for denied operations in checkPermission function ([#2053](https://github.com/reearth/reearth-flow/pull/2053)) [`9726de`](https://github.com/reearth/reearth-flow/commit/9726de)

#### Miscellaneous Tasks

- Update reearth-accounts and various dependencies to latest versions ([#2037](https://github.com/reearth/reearth-flow/pull/2037)) [`1b360c`](https://github.com/reearth/reearth-flow/commit/1b360c)

### api, ui

#### 🔧 Bug Fixes

- Allow for null defaultValues in parameters[FLOW-DEV-60] ([#2032](https://github.com/reearth/reearth-flow/pull/2032)) [`4bf103`](https://github.com/reearth/reearth-flow/commit/4bf103)

#### ✨ Refactor

- Move snapshot saving on debug run from ui to server within RunProject[FLOW-DEV-61] ([#2034](https://github.com/reearth/reearth-flow/pull/2034)) [`d5c5ec`](https://github.com/reearth/reearth-flow/commit/d5c5ec)

### deployment

#### 🔧 Bug Fixes

- Add nil checks and corresponding error messages for deployment operations ([#2060](https://github.com/reearth/reearth-flow/pull/2060)) [`659e6d`](https://github.com/reearth/reearth-flow/commit/659e6d)

### engine

#### 🚀 Features

- CityGML 3.0 child feature extraction ([#2056](https://github.com/reearth/reearth-flow/pull/2056)) [`e4b5ba`](https://github.com/reearth/reearth-flow/commit/e4b5ba)
- Implement skyline packer with iterative downsampling and damage tracking ([#2047](https://github.com/reearth/reearth-flow/pull/2047)) [`99cba4`](https://github.com/reearth/reearth-flow/commit/99cba4)
- Basic CityGML 3.0 reader ([#2036](https://github.com/reearth/reearth-flow/pull/2036)) [`a1eda4`](https://github.com/reearth/reearth-flow/commit/a1eda4)

#### 🔧 Bug Fixes

- Line on line overlayer performance improvements ([#2054](https://github.com/reearth/reearth-flow/pull/2054)) [`6a034c`](https://github.com/reearth/reearth-flow/commit/6a034c)
- Correct &#x60;_lod&#x60; attribute using both feature and branch info ([#2050](https://github.com/reearth/reearth-flow/pull/2050)) [`731bde`](https://github.com/reearth/reearth-flow/commit/731bde)

### permission

#### 🔧 Bug Fixes

- Refactor permission checking logic and update related tests ([#2059](https://github.com/reearth/reearth-flow/pull/2059)) [`c7c53e`](https://github.com/reearth/reearth-flow/commit/c7c53e)

### ui

#### 🚀 Features

- Implement project lock&#x2F;unlock functionality [FLOW-DEV-23] ([#2048](https://github.com/reearth/reearth-flow/pull/2048)) [`352707`](https://github.com/reearth/reearth-flow/commit/352707)
- Wysiwyg text editor for note node [FLOW-DEV-28] ([#2055](https://github.com/reearth/reearth-flow/pull/2055)) [`e5b914`](https://github.com/reearth/reearth-flow/commit/e5b914)

#### 🔧 Bug Fixes

- Improve synchronization handling and rollback visibility in useYjsSetup [FLOW-DEV-74] ([#2046](https://github.com/reearth/reearth-flow/pull/2046)) [`cdaa05`](https://github.com/reearth/reearth-flow/commit/cdaa05)
- Update CSS class for empty paragraph styling in NoteNode component ([#2063](https://github.com/reearth/reearth-flow/pull/2063)) [`556a6d`](https://github.com/reearth/reearth-flow/commit/556a6d)
- Update edge styling for queued job status in DefaultEdge component [FLOW-DEV-22] ([#2062](https://github.com/reearth/reearth-flow/pull/2062)) [`b51f5e`](https://github.com/reearth/reearth-flow/commit/b51f5e)
- Debug Workflow Variables Number Constraints and Choice Config Additions [FLOW-DEV-19] ([#2013](https://github.com/reearth/reearth-flow/pull/2013)) [`5a526b`](https://github.com/reearth/reearth-flow/commit/5a526b)
- Implement paste prevention mechanism in useCanvasCopyPaste [FLOW-DEV-73] ([#2044](https://github.com/reearth/reearth-flow/pull/2044)) [`1dc021`](https://github.com/reearth/reearth-flow/commit/1dc021)
- Add anyOf for Expr definitions check for RJSF fields [FLOW-DEV-70] ([#2042](https://github.com/reearth/reearth-flow/pull/2042)) [`be1ea9`](https://github.com/reearth/reearth-flow/commit/be1ea9)

#### Miscellaneous Tasks

- April 2026 Dependencies Updates [FLOW-DEV-68] ([#2039](https://github.com/reearth/reearth-flow/pull/2039)) [`8de073`](https://github.com/reearth/reearth-flow/commit/8de073)

### websocket

#### 🔧 Bug Fixes

- Drop sync_task write lock (rebuild from [#2040](https://github.com/reearth/reearth-flow/pull/2040) baseline) ([#2057](https://github.com/reearth/reearth-flow/pull/2057)) [`cf4348`](https://github.com/reearth/reearth-flow/commit/cf4348)
- Minimize write lock duration in sync_task to prevent update contention [`04b212`](https://github.com/reearth/reearth-flow/commit/04b212)
- Revert sync_task to read lock — write lock caused update contention [`6c9e26`](https://github.com/reearth/reearth-flow/commit/6c9e26)
- Fix versioning, race condition, and position drift after rollback ([#2051](https://github.com/reearth/reearth-flow/pull/2051)) [`a4c92a`](https://github.com/reearth/reearth-flow/commit/a4c92a)
- Prevent data corruption on rollback with concurrent editors ([#2045](https://github.com/reearth/reearth-flow/pull/2045)) [`44a927`](https://github.com/reearth/reearth-flow/commit/44a927)
- Improve collaborative editing reliability and security ([#2040](https://github.com/reearth/reearth-flow/pull/2040)) [`bc3eb0`](https://github.com/reearth/reearth-flow/commit/bc3eb0)

## 0.1.0-alpha.13 - 2026-04-07

### engine

#### 🔧 Bug Fixes

- Revert process timeout ([#2028](https://github.com/reearth/reearth-flow/pull/2028)) [`45065a`](https://github.com/reearth/reearth-flow/commit/45065a)

#### ✨ Refactor

- Migrating intermediate data from edges to ports with backward-compatibility ([#2021](https://github.com/reearth/reearth-flow/pull/2021)) [`88817b`](https://github.com/reearth/reearth-flow/commit/88817b)
- Remove PLATEAU-specific feature.metadata ([#1953](https://github.com/reearth/reearth-flow/pull/1953)) [`5b22d1`](https://github.com/reearth/reearth-flow/commit/5b22d1)

#### Miscellaneous Tasks

- Remove edge-based intermediate data writing ([#2033](https://github.com/reearth/reearth-flow/pull/2033)) [`653ff8`](https://github.com/reearth/reearth-flow/commit/653ff8)
- Added tests for feature writing ([#2027](https://github.com/reearth/reearth-flow/pull/2027)) [`795491`](https://github.com/reearth/reearth-flow/commit/795491)

### ui

#### 🚀 Features

- Debug Run Intermediate Data move from edge to output port [FLOW-DEV-50] ([#2029](https://github.com/reearth/reearth-flow/pull/2029)) [`79010d`](https://github.com/reearth/reearth-flow/commit/79010d)

#### 🔧 Bug Fixes

- Enhance rjsfIdToPath function to handle additional field ID formats [FLOW-DEV-59] ([#2031](https://github.com/reearth/reearth-flow/pull/2031)) [`b1ee7b`](https://github.com/reearth/reearth-flow/commit/b1ee7b)
- Enhance LOD handling with refs for selected feature and overlay state ([#2026](https://github.com/reearth/reearth-flow/pull/2026)) [`d9b0f7`](https://github.com/reearth/reearth-flow/commit/d9b0f7)

#### 📖 Documentation

- Refactor CLAUDE.md into AGENTS.md and docs&#x2F; ([#2024](https://github.com/reearth/reearth-flow/pull/2024)) [`73b0e4`](https://github.com/reearth/reearth-flow/commit/73b0e4)

## 0.1.0-alpha.12 - 2026-03-31

### Server

#### 📖 Documentation

- Refactor CLAUDE.md into AGENTS.md and dev-docs ([#2025](https://github.com/reearth/reearth-flow/pull/2025)) [`499640`](https://github.com/reearth/reearth-flow/commit/499640)

### Misc

#### 📖 Documentation

- Refactor CLAUDE.md into AGENTS.md and structured docs ([#2023](https://github.com/reearth/reearth-flow/pull/2023)) [`3cc368`](https://github.com/reearth/reearth-flow/commit/3cc368)

### engine

#### 🚀 Features

- Create neighbor finder action ([#2007](https://github.com/reearth/reearth-flow/pull/2007)) [`845ad1`](https://github.com/reearth/reearth-flow/commit/845ad1)

#### 🔧 Bug Fixes

- Exclude unshared edges from fld quality check error count ([#2018](https://github.com/reearth/reearth-flow/pull/2018)) [`50fc70`](https://github.com/reearth/reearth-flow/commit/50fc70)
- Fix UnsharedEdgeDetector and fld workflow issues ([#2014](https://github.com/reearth/reearth-flow/pull/2014)) [`5ac15b`](https://github.com/reearth/reearth-flow/commit/5ac15b)
- Filter only CompositeSurface in continuity check, exclude MultiSurface ([#2012](https://github.com/reearth/reearth-flow/pull/2012)) [`17a1a0`](https://github.com/reearth/reearth-flow/commit/17a1a0)
- Fixed false positive issues of PLATEAU QC for Okayama and Gifu data ([#2011](https://github.com/reearth/reearth-flow/pull/2011)) [`201372`](https://github.com/reearth/reearth-flow/commit/201372)

#### ⚡️ Performance

- Fix pipeline stalls and optimize geometry overlap detection ([#2016](https://github.com/reearth/reearth-flow/pull/2016)) [`353133`](https://github.com/reearth/reearth-flow/commit/353133)

### ui

#### 🚀 Features

- Add assets and cms integration to debug and trigger workflow variables [FLOW-DEV-27] ([#2020](https://github.com/reearth/reearth-flow/pull/2020)) [`742502`](https://github.com/reearth/reearth-flow/commit/742502)
- Action Param Awareness and YJS Additions [FLOW-FE-429] ([#1998](https://github.com/reearth/reearth-flow/pull/1998)) [`ca9157`](https://github.com/reearth/reearth-flow/commit/ca9157)

#### 🔧 Bug Fixes

- Cesium default Camera Issues and doubleClick Behaviour Fix [FLOW-DEV-29] ([#2022](https://github.com/reearth/reearth-flow/pull/2022)) [`ec976c`](https://github.com/reearth/reearth-flow/commit/ec976c)

### 

#### 📖 Documentation

- Refactor CLAUDE.md into AGENTS.md and structured docs ([#2023](https://github.com/reearth/reearth-flow/pull/2023)) [`3cc368`](https://github.com/reearth/reearth-flow/commit/3cc368)

## 0.1.0-alpha.11 - 2026-03-24

### engine

#### 🚀 Features

- Implemented NullAttributeMapper ([#1984](https://github.com/reearth/reearth-flow/pull/1984)) [`30a71a`](https://github.com/reearth/reearth-flow/commit/30a71a)

#### 🔧 Bug Fixes

- Fix CityObjectGroup xlink validation to check against global gml_ids ([#2010](https://github.com/reearth/reearth-flow/pull/2010)) [`4e80f5`](https://github.com/reearth/reearth-flow/commit/4e80f5)
- Fix bldg data-convert attribute errors with a newly added 01-bldg&#x2F;ward test ([#2006](https://github.com/reearth/reearth-flow/pull/2006)) [`a7568e`](https://github.com/reearth/reearth-flow/commit/a7568e)
- Fix MVT layer name for 11-gen data-convert workflow ([#2009](https://github.com/reearth/reearth-flow/pull/2009)) [`10e746`](https://github.com/reearth/reearth-flow/commit/10e746)
- Correct gml:id validation logic for CityObjectGroup ([#2005](https://github.com/reearth/reearth-flow/pull/2005)) [`33aa66`](https://github.com/reearth/reearth-flow/commit/33aa66)
- Skip features of different city code for non-designated city datasets ([#2001](https://github.com/reearth/reearth-flow/pull/2001)) [`e70baa`](https://github.com/reearth/reearth-flow/commit/e70baa)
- Bug fixes for area calculation and sun position calculation ([#2002](https://github.com/reearth/reearth-flow/pull/2002)) [`c8edea`](https://github.com/reearth/reearth-flow/commit/c8edea)
- Use single SchemaResolver for all schema locations in XML validator ([#2000](https://github.com/reearth/reearth-flow/pull/2000)) [`1b0915`](https://github.com/reearth/reearth-flow/commit/1b0915)

### ui

#### 🚀 Features

- Add custom action schema editor to SchemaForm component ([#2004](https://github.com/reearth/reearth-flow/pull/2004)) [`6b7f4f`](https://github.com/reearth/reearth-flow/commit/6b7f4f)

#### 🔧 Bug Fixes

- Ensure correct debugRun state update based on jobId match ([#2008](https://github.com/reearth/reearth-flow/pull/2008)) [`c58763`](https://github.com/reearth/reearth-flow/commit/c58763)
- Workflow vars in the debug run settings ([#2003](https://github.com/reearth/reearth-flow/pull/2003)) [`f43f31`](https://github.com/reearth/reearth-flow/commit/f43f31)
- Optimize rendering for GeoJson and CityGml components [FLOW-FE-392] ([#1993](https://github.com/reearth/reearth-flow/pull/1993)) [`a7c2c2`](https://github.com/reearth/reearth-flow/commit/a7c2c2)

### workflow

#### 🔧 Bug Fixes

- Handle empty default values in workflow variables ([#1999](https://github.com/reearth/reearth-flow/pull/1999)) [`18c945`](https://github.com/reearth/reearth-flow/commit/18c945)

## 0.1.0-alpha.10 - 2026-03-17

### engine

#### 🚀 Features

- Adequate place judgement for the solar radiation workflow ([#1994](https://github.com/reearth/reearth-flow/pull/1994)) [`4828e2`](https://github.com/reearth/reearth-flow/commit/4828e2)
- Action DateTimeConverter ([#1977](https://github.com/reearth/reearth-flow/pull/1977)) [`8a2522`](https://github.com/reearth/reearth-flow/commit/8a2522)
- CityGML writer appearance support ([#1985](https://github.com/reearth/reearth-flow/pull/1985)) [`ae3491`](https://github.com/reearth/reearth-flow/commit/ae3491)
- Add CenterPointReplacer parameters and implement interior point calculation for polygons ([#1979](https://github.com/reearth/reearth-flow/pull/1979)) [`f902b9`](https://github.com/reearth/reearth-flow/commit/f902b9)
- Add sanitization method to JSONFragmenterParam for attribute name processing [`3ce766`](https://github.com/reearth/reearth-flow/commit/3ce766)
- Add group_by support to UnsharedEdgeDetector ([#1987](https://github.com/reearth/reearth-flow/pull/1987)) [`27caa9`](https://github.com/reearth/reearth-flow/commit/27caa9)
- Add JSONFragmenter processor for fragmenting JSON documents ([#1983](https://github.com/reearth/reearth-flow/pull/1983)) [`91ae43`](https://github.com/reearth/reearth-flow/commit/91ae43)
- Interpretable plateau-tiles-test by splitting conv and test stages ([#1973](https://github.com/reearth/reearth-flow/pull/1973)) [`346eb5`](https://github.com/reearth/reearth-flow/commit/346eb5)
- Added zstd support for disk-backed actions ([#1976](https://github.com/reearth/reearth-flow/pull/1976)) [`526aaa`](https://github.com/reearth/reearth-flow/commit/526aaa)

#### 🔧 Bug Fixes

- Remove overly aggressive backpressure that caused pipeline stalls ([#1996](https://github.com/reearth/reearth-flow/pull/1996)) [`4935a6`](https://github.com/reearth/reearth-flow/commit/4935a6)
- Prevent OOM during artifact upload by gating file reads with semaphore ([#1995](https://github.com/reearth/reearth-flow/pull/1995)) [`9a2791`](https://github.com/reearth/reearth-flow/commit/9a2791)
- Cesium writer skip empty node ([#1992](https://github.com/reearth/reearth-flow/pull/1992)) [`4a21f3`](https://github.com/reearth/reearth-flow/commit/4a21f3)
- Fix address extraction with multiple locality names ([#1990](https://github.com/reearth/reearth-flow/pull/1990)) [`2ff826`](https://github.com/reearth/reearth-flow/commit/2ff826)
- Allow sink not connected to any source and skip DAG building for them ([#1986](https://github.com/reearth/reearth-flow/pull/1986)) [`17984f`](https://github.com/reearth/reearth-flow/commit/17984f)
- Skip unreachable remote schemas in XML validator ([#1978](https://github.com/reearth/reearth-flow/pull/1978)) [`aa54f4`](https://github.com/reearth/reearth-flow/commit/aa54f4)

### ui

#### 🚀 Features

- Improve awareness to show other user selections and action interactions [FLOW-FE-341] ([#1988](https://github.com/reearth/reearth-flow/pull/1988)) [`bc7f4c`](https://github.com/reearth/reearth-flow/commit/bc7f4c)

#### 🔧 Bug Fixes

- Update search panel headers and localization for action names ([#1991](https://github.com/reearth/reearth-flow/pull/1991)) [`df2676`](https://github.com/reearth/reearth-flow/commit/df2676)
- Enable onNodesDisable functionality and improve edge rendering condition [FLOW-FE-337] ([#1857](https://github.com/reearth/reearth-flow/pull/1857)) [`e9cf52`](https://github.com/reearth/reearth-flow/commit/e9cf52)
- Prevent previously selected actions when adding batch or note on dnd [FLOW-FE-424] ([#1982](https://github.com/reearth/reearth-flow/pull/1982)) [`a628d3`](https://github.com/reearth/reearth-flow/commit/a628d3)
- Adjust z-index for selected action nodes to replicate manual elevation behavior [`ff6379`](https://github.com/reearth/reearth-flow/commit/ff6379)
- Various UI issues around edges ([#1980](https://github.com/reearth/reearth-flow/pull/1980)) [`53dfe3`](https://github.com/reearth/reearth-flow/commit/53dfe3)

#### ✨ Refactor

- Remove Maplibre and use only Cesium for Geo Visualization [FLOW-FE-418] ([#1981](https://github.com/reearth/reearth-flow/pull/1981)) [`592c65`](https://github.com/reearth/reearth-flow/commit/592c65)

#### Miscellaneous Tasks

- March 2026 Dependencies Updates ([#1989](https://github.com/reearth/reearth-flow/pull/1989)) [`c788af`](https://github.com/reearth/reearth-flow/commit/c788af)

## 0.1.0-alpha.9 - 2026-03-10

### Misc

#### 🚀 Features

- Redoing the commit ([#1962](https://github.com/reearth/reearth-flow/pull/1962)) that added citygml output for the solar workflow ([#1972](https://github.com/reearth/reearth-flow/pull/1972)) [`0c11dc`](https://github.com/reearth/reearth-flow/commit/0c11dc)

### engine

#### 🚀 Features

- Cross-file xlink:href reference of features and geometry ([#1966](https://github.com/reearth/reearth-flow/pull/1966)) [`937f1e`](https://github.com/reearth/reearth-flow/commit/937f1e)
- Add AttributeRangeMapper for mapping attribute values to ranges ([#1941](https://github.com/reearth/reearth-flow/pull/1941)) [`761aa8`](https://github.com/reearth/reearth-flow/commit/761aa8)

#### 🔧 Bug Fixes

- Enhance CZML writer parameter sanitization and auto-detect epoch for numeric time values ([#1968](https://github.com/reearth/reearth-flow/pull/1968)) [`b64e43`](https://github.com/reearth/reearth-flow/commit/b64e43)
- Revert &quot;feat: citygml  ([#1962](https://github.com/reearth/reearth-flow/pull/1962))&quot; ([#1965](https://github.com/reearth/reearth-flow/pull/1965)) [`3d02e6`](https://github.com/reearth/reearth-flow/commit/3d02e6)
- Add color and height attributes for polygon styling in CZML export ([#1964](https://github.com/reearth/reearth-flow/pull/1964)) [`1825a7`](https://github.com/reearth/reearth-flow/commit/1825a7)

#### 🧪 Testing

- Add integration tests for user-facing log and action log output ([#1971](https://github.com/reearth/reearth-flow/pull/1971)) [`ebe502`](https://github.com/reearth/reearth-flow/commit/ebe502)

### ui

#### 🚀 Features

- Auto-selection on action creation + auto-connect new action from previously selected action [FLOW-FE-333] ([#1938](https://github.com/reearth/reearth-flow/pull/1938)) [`b308e8`](https://github.com/reearth/reearth-flow/commit/b308e8)
- Show subscription status of debug run for awareness [FLOW-FE-384] ([#1970](https://github.com/reearth/reearth-flow/pull/1970)) [`edd5a5`](https://github.com/reearth/reearth-flow/commit/edd5a5)

#### 🔧 Bug Fixes

- Dnd auto-select fix and optimize geometry processing for fly-to-behaviour [FLOW-FE-420] ([#1974](https://github.com/reearth/reearth-flow/pull/1974)) [`269268`](https://github.com/reearth/reearth-flow/commit/269268)
- Correct VirtualizedTable Search Rendering &amp; Enhance Search Panel Interactions [FLOW-FE-411] ([#1963](https://github.com/reearth/reearth-flow/pull/1963)) [`556f49`](https://github.com/reearth/reearth-flow/commit/556f49)
- Min zoom level and datetime ([#1945](https://github.com/reearth/reearth-flow/pull/1945)) [`6df43b`](https://github.com/reearth/reearth-flow/commit/6df43b)
- Improve GeoJSON Data Columnizer Formatting, Performance &amp; Viewer Feature Controls [FLOW-FE-409] ([#1948](https://github.com/reearth/reearth-flow/pull/1948)) [`5a3b37`](https://github.com/reearth/reearth-flow/commit/5a3b37)
- Add workflow path handling for input&#x2F;output router for dnd subworkflows in createYWorkflow [FLOW-FE-410] ([#1958](https://github.com/reearth/reearth-flow/pull/1958)) [`d644bf`](https://github.com/reearth/reearth-flow/commit/d644bf)
- Prevent workflow variable dialog focus on other user movements and refetch fresh variables ([#1960](https://github.com/reearth/reearth-flow/pull/1960)) [`75df56`](https://github.com/reearth/reearth-flow/commit/75df56)

### 

#### 🚀 Features

- Redoing the commit ([#1962](https://github.com/reearth/reearth-flow/pull/1962)) that added citygml output for the solar workflow ([#1972](https://github.com/reearth/reearth-flow/pull/1972)) [`0c11dc`](https://github.com/reearth/reearth-flow/commit/0c11dc)

## 0.1.0-alpha.8 - 2026-03-03

### Misc

#### 🚀 Features

- Citygml  ([#1962](https://github.com/reearth/reearth-flow/pull/1962)) [`0fe7b5`](https://github.com/reearth/reearth-flow/commit/0fe7b5)

### engine

#### 🚀 Features

- Add CoordinateExtractor geometry processor ([#1950](https://github.com/reearth/reearth-flow/pull/1950)) [`8a8462`](https://github.com/reearth/reearth-flow/commit/8a8462)

#### 🔧 Bug Fixes

- Qc workflows bug fixes ([#1961](https://github.com/reearth/reearth-flow/pull/1961)) [`762315`](https://github.com/reearth/reearth-flow/commit/762315)
- Add lod0,2,3 processing to data-convert 10-wtr workflow ([#1959](https://github.com/reearth/reearth-flow/pull/1959)) [`c4ae63`](https://github.com/reearth/reearth-flow/commit/c4ae63)
- MVT preserve CityGML feature attribute order ([#1957](https://github.com/reearth/reearth-flow/pull/1957)) [`6b3f7c`](https://github.com/reearth/reearth-flow/commit/6b3f7c)
- Sun position calculator time format ([#1951](https://github.com/reearth/reearth-flow/pull/1951)) [`b0eedb`](https://github.com/reearth/reearth-flow/commit/b0eedb)
- Decompressor util memory fix ([#1952](https://github.com/reearth/reearth-flow/pull/1952)) [`a31461`](https://github.com/reearth/reearth-flow/commit/a31461)
- Use native certificate store for HTTPS requests in HTTPCaller ([#1955](https://github.com/reearth/reearth-flow/pull/1955)) [`9c86b5`](https://github.com/reearth/reearth-flow/commit/9c86b5)
- CZMLWriter numeric time support ([#1954](https://github.com/reearth/reearth-flow/pull/1954)) [`3bea70`](https://github.com/reearth/reearth-flow/commit/3bea70)
- Oom fix for qc fld workflow ([#1947](https://github.com/reearth/reearth-flow/pull/1947)) [`3caf3e`](https://github.com/reearth/reearth-flow/commit/3caf3e)
- Atlas packing skip large texture ([#1946](https://github.com/reearth/reearth-flow/pull/1946)) [`861b84`](https://github.com/reearth/reearth-flow/commit/861b84)
- Enable draco compression for all data-convert workflows and fix tests ([#1942](https://github.com/reearth/reearth-flow/pull/1942)) [`cbc0fc`](https://github.com/reearth/reearth-flow/commit/cbc0fc)
- Fix solid inspection related errors ([#1934](https://github.com/reearth/reearth-flow/pull/1934)) [`b2b791`](https://github.com/reearth/reearth-flow/commit/b2b791)

#### 📖 Documentation

- Move PLATEAU data attribution to testing&#x2F;data&#x2F;README.md ([#1944](https://github.com/reearth/reearth-flow/pull/1944)) [`9e254b`](https://github.com/reearth/reearth-flow/commit/9e254b)

#### 🧪 Testing

- Consolidate test crates and shared fixtures into testing&#x2F; ([#1943](https://github.com/reearth/reearth-flow/pull/1943)) [`7c90c8`](https://github.com/reearth/reearth-flow/commit/7c90c8)

#### Miscellaneous Tasks

- Bump Rust toolchain and upgrade dependencies ([#1956](https://github.com/reearth/reearth-flow/pull/1956)) [`58ce8d`](https://github.com/reearth/reearth-flow/commit/58ce8d)

### 

#### 🚀 Features

- Citygml  ([#1962](https://github.com/reearth/reearth-flow/pull/1962)) [`0fe7b5`](https://github.com/reearth/reearth-flow/commit/0fe7b5)

## 0.1.0-alpha.7 - 2026-02-24

### engine

#### 🚀 Features

- Add merge filter attributes to SpatialFilter [FLOW-T-133] ([#1936](https://github.com/reearth/reearth-flow/pull/1936)) [`bdd5bd`](https://github.com/reearth/reearth-flow/commit/bdd5bd)
- Implement xlink:href parsing and update tests ([#1928](https://github.com/reearth/reearth-flow/pull/1928)) [`19c99e`](https://github.com/reearth/reearth-flow/commit/19c99e)

#### 🔧 Bug Fixes

- Fix featureLodSplitter and nusamai wrong UV with mixed geometry type ([#1935](https://github.com/reearth/reearth-flow/pull/1935)) [`bc481e`](https://github.com/reearth/reearth-flow/commit/bc481e)
- PLATEAU4 flattener existing attribute tracing per feature type ([#1933](https://github.com/reearth/reearth-flow/pull/1933)) [`d11ddd`](https://github.com/reearth/reearth-flow/commit/d11ddd)
- Update PROJ database by upgrading Docker image ([#1932](https://github.com/reearth/reearth-flow/pull/1932)) [`cc420e`](https://github.com/reearth/reearth-flow/commit/cc420e)
- Increase HTTP timeout and improve error diagnostics ([#1931](https://github.com/reearth/reearth-flow/pull/1931)) [`6c3f86`](https://github.com/reearth/reearth-flow/commit/6c3f86)
- Solar workflow minor fixes ([#1930](https://github.com/reearth/reearth-flow/pull/1930)) [`984163`](https://github.com/reearth/reearth-flow/commit/984163)
- Update Bounds struct to use Option for min_z and max_z values ([#1929](https://github.com/reearth/reearth-flow/pull/1929)) [`6ed142`](https://github.com/reearth/reearth-flow/commit/6ed142)
- Implement underground facility data-convert workflow and add test ([#1911](https://github.com/reearth/reearth-flow/pull/1911)) [`d302a1`](https://github.com/reearth/reearth-flow/commit/d302a1)

#### ✨ Refactor

- Refactor XML schema compilation to eliminate duplication ([#1926](https://github.com/reearth/reearth-flow/pull/1926)) [`99990c`](https://github.com/reearth/reearth-flow/commit/99990c)

#### Miscellaneous Tasks

- Draco version update ([#1940](https://github.com/reearth/reearth-flow/pull/1940)) [`f1daa1`](https://github.com/reearth/reearth-flow/commit/f1daa1)
- Remove .cargo&#x2F;config.toml ([#1925](https://github.com/reearth/reearth-flow/pull/1925)) [`d8ea3a`](https://github.com/reearth/reearth-flow/commit/d8ea3a)

### ui

#### 🚀 Features

- Enhance CityGML data handling with LOD worker integration [FLOW-FE-408] ([#1939](https://github.com/reearth/reearth-flow/pull/1939)) [`ccb6c5`](https://github.com/reearth/reearth-flow/commit/ccb6c5)
- LOD Switcher In Feature Details [FLOW-FE-390] ([#1915](https://github.com/reearth/reearth-flow/pull/1915)) [`653d6b`](https://github.com/reearth/reearth-flow/commit/653d6b)

## 0.1.0-alpha.6 - 2026-02-17

### Misc

#### 

- Vv0.1.0 [`2f1cbd`](https://github.com/reearth/reearth-flow/commit/2f1cbd)

### api

#### 🔧 Bug Fixes

- Switch Flow to the shared GraphQL client ([#1894](https://github.com/reearth/reearth-flow/pull/1894)) [`78d73d`](https://github.com/reearth/reearth-flow/commit/78d73d)

### api,subsucriber

#### 🔧 Bug Fixes

- Upgrade go version ([#1923](https://github.com/reearth/reearth-flow/pull/1923)) [`c9559c`](https://github.com/reearth/reearth-flow/commit/c9559c)

### engine

#### 🚀 Features

- Solar potential workflow ([#1924](https://github.com/reearth/reearth-flow/pull/1924)) [`0cf980`](https://github.com/reearth/reearth-flow/commit/0cf980)
- Add PLATEAU4 quality check workflow for OtherConstruction (cons) ([#1919](https://github.com/reearth/reearth-flow/pull/1919)) [`5ac614`](https://github.com/reearth/reearth-flow/commit/5ac614)
- Replace libxml DOM parsing with pure Rust streaming XML processing ([#1912](https://github.com/reearth/reearth-flow/pull/1912)) [`166166`](https://github.com/reearth/reearth-flow/commit/166166)
- Center point replacer properly implemented ([#1913](https://github.com/reearth/reearth-flow/pull/1913)) [`dd92db`](https://github.com/reearth/reearth-flow/commit/dd92db)

#### 🔧 Bug Fixes

- Fix XML fragmenter producing corrupted output for UTF-8 BOM input ([#1922](https://github.com/reearth/reearth-flow/pull/1922)) [`8e8ea7`](https://github.com/reearth/reearth-flow/commit/8e8ea7)
- Interior overlap false positive ([#1920](https://github.com/reearth/reearth-flow/pull/1920)) [`830a82`](https://github.com/reearth/reearth-flow/commit/830a82)
- Fix tileset.json properties order and set rank_code&#x2F;rankOrg_code to number type ([#1917](https://github.com/reearth/reearth-flow/pull/1917)) [`f36739`](https://github.com/reearth/reearth-flow/commit/f36739)
- Fix fld cesium tileset naming ([#1914](https://github.com/reearth/reearth-flow/pull/1914)) [`c81a8a`](https://github.com/reearth/reearth-flow/commit/c81a8a)

#### Miscellaneous Tasks

- Clean up unused XML schemas, libxml2 dependency ([#1918](https://github.com/reearth/reearth-flow/pull/1918)) [`c63f32`](https://github.com/reearth/reearth-flow/commit/c63f32)

### ui

#### 🔧 Bug Fixes

- Some expressions not seen as expressions ([#1921](https://github.com/reearth/reearth-flow/pull/1921)) [`b90097`](https://github.com/reearth/reearth-flow/commit/b90097)

### 

#### 

- Vv0.1.0 [`2f1cbd`](https://github.com/reearth/reearth-flow/commit/2f1cbd)

## 0.1.0-alpha.5 - 2026-02-10

### api

#### 🚀 Features

- Add worker max retries and use spot VMs configuration ([#1899](https://github.com/reearth/reearth-flow/pull/1899)) [`417030`](https://github.com/reearth/reearth-flow/commit/417030)
- Add max run duration configuration for worker ([#1892](https://github.com/reearth/reearth-flow/pull/1892)) [`94029c`](https://github.com/reearth/reearth-flow/commit/94029c)
- Add CancelJob endpoint to cancel running jobs via API trigger ([#1890](https://github.com/reearth/reearth-flow/pull/1890)) [`7f0ae4`](https://github.com/reearth/reearth-flow/commit/7f0ae4)

#### ✨ Refactor

- Extract job cancel endpoint into dedicated handler ([#1902](https://github.com/reearth/reearth-flow/pull/1902)) [`25ad01`](https://github.com/reearth/reearth-flow/commit/25ad01)

### engine

#### 🚀 Features

- Add unf quality check workflow ([#1906](https://github.com/reearth/reearth-flow/pull/1906)) [`af935e`](https://github.com/reearth/reearth-flow/commit/af935e)
- Add workflow and profile configuration for PLATEAU4 data conversion (09-unf) ([#1903](https://github.com/reearth/reearth-flow/pull/1903)) [`ea446f`](https://github.com/reearth/reearth-flow/commit/ea446f)
- Solar potential workflow (WIP) ([#1901](https://github.com/reearth/reearth-flow/pull/1901)) [`abb853`](https://github.com/reearth/reearth-flow/commit/abb853)
- Output cesium 3D tiles &#x60;EXT_structural_metadata&#x60; integers with dynamic bit width ([#1895](https://github.com/reearth/reearth-flow/pull/1895)) [`019816`](https://github.com/reearth/reearth-flow/commit/019816)
- Implement quality-check workflow for Generic City Object ([#1891](https://github.com/reearth/reearth-flow/pull/1891)) [`8e1f70`](https://github.com/reearth/reearth-flow/commit/8e1f70)
- Add tunnel support in plateau4 data conversion ([#1882](https://github.com/reearth/reearth-flow/pull/1882)) [`55c461`](https://github.com/reearth/reearth-flow/commit/55c461)

#### 🔧 Bug Fixes

- Refactor and test tunnel workflow ([#1910](https://github.com/reearth/reearth-flow/pull/1910)) [`01e516`](https://github.com/reearth/reearth-flow/commit/01e516)
- Bug fixes for PLATEAU qc workflows ([#1909](https://github.com/reearth/reearth-flow/pull/1909)) [`40a1c6`](https://github.com/reearth/reearth-flow/commit/40a1c6)
- MVT writer respect feature order ([#1907](https://github.com/reearth/reearth-flow/pull/1907)) [`7049a6`](https://github.com/reearth/reearth-flow/commit/7049a6)
- Memory management improvements for accumulating processors ([#1897](https://github.com/reearth/reearth-flow/pull/1897)) [`c6f96d`](https://github.com/reearth/reearth-flow/commit/c6f96d)
- Local performance improvements ([#1888](https://github.com/reearth/reearth-flow/pull/1888)) [`d92c41`](https://github.com/reearth/reearth-flow/commit/d92c41)
- Ignore whitespace in Excel cell markers for PLATEAU object list ([#1893](https://github.com/reearth/reearth-flow/pull/1893)) [`3f721c`](https://github.com/reearth/reearth-flow/commit/3f721c)
- Arc wrapping of features ([#1886](https://github.com/reearth/reearth-flow/pull/1886)) [`4635d7`](https://github.com/reearth/reearth-flow/commit/4635d7)
- Fix nested features attributes in bridge data-convert workflow ([#1884](https://github.com/reearth/reearth-flow/pull/1884)) [`382754`](https://github.com/reearth/reearth-flow/commit/382754)

### ui

#### 🔧 Bug Fixes

- Add onShowFeatureDetailsOverlay prop to visualization components and fix setSelectedFeatureId to null fix ([#1908](https://github.com/reearth/reearth-flow/pull/1908)) [`2f7c7c`](https://github.com/reearth/reearth-flow/commit/2f7c7c)
- Add workflow path to yWorkflowConstructor on import [FLOW-FE-397] ([#1905](https://github.com/reearth/reearth-flow/pull/1905)) [`173ad5`](https://github.com/reearth/reearth-flow/commit/173ad5)
- Use job subscription status to ensure output data is always available [FLOW-FE-388] ([#1898](https://github.com/reearth/reearth-flow/pull/1898)) [`462b8c`](https://github.com/reearth/reearth-flow/commit/462b8c)
- Cesium doesn&[#39](https://github.com/reearth/reearth-flow/pull/39);t fly to feature on double click and prevent re-render of Cesium Viewer when selectedFeature changes [FLOW-FE-391] ([#1889](https://github.com/reearth/reearth-flow/pull/1889)) [`e2983a`](https://github.com/reearth/reearth-flow/commit/e2983a)
- Added cleanup to setSelectedFeatureId to null if data changes ([#1896](https://github.com/reearth/reearth-flow/pull/1896)) [`74806c`](https://github.com/reearth/reearth-flow/commit/74806c)
- Improve loading state management in useStreamingDebugRunQuery and refactor streamDecompressZstd ([#1887](https://github.com/reearth/reearth-flow/pull/1887)) [`7fc892`](https://github.com/reearth/reearth-flow/commit/7fc892)
- Heavily nested workflow intermediate data not showing [FLOW-FE-364] ([#1867](https://github.com/reearth/reearth-flow/pull/1867)) [`f8c817`](https://github.com/reearth/reearth-flow/commit/f8c817)
- Limit run from selected to only work on successful debug runs [FLOW-FE-386] ([#1881](https://github.com/reearth/reearth-flow/pull/1881)) [`bd620d`](https://github.com/reearth/reearth-flow/commit/bd620d)
- Geometry not showing under Geometry heading in Feature Details [FLOW-FE-377] ([#1883](https://github.com/reearth/reearth-flow/pull/1883)) [`d9ca3c`](https://github.com/reearth/reearth-flow/commit/d9ca3c)

#### Miscellaneous Tasks

- February 2026 Dependency Updates [FLOW-FE-367] ([#1904](https://github.com/reearth/reearth-flow/pull/1904)) [`66b86d`](https://github.com/reearth/reearth-flow/commit/66b86d)

## 0.1.0-alpha.4 - 2026-02-03

### ci

#### 🔧 Bug Fixes

- Remove CHANGELOG.md from CI workflow file checks ([#1873](https://github.com/reearth/reearth-flow/pull/1873)) [`292f1f`](https://github.com/reearth/reearth-flow/commit/292f1f)

### engine

#### 🚀 Features

- Implement properties in &#x60;tileset.json&#x60; with schemas fixes ([#1879](https://github.com/reearth/reearth-flow/pull/1879)) [`9c168d`](https://github.com/reearth/reearth-flow/commit/9c168d)
- Add CZML timeseries support for reader and writer ([#1875](https://github.com/reearth/reearth-flow/pull/1875)) [`07cd3c`](https://github.com/reearth/reearth-flow/commit/07cd3c)
- Implement &#x60;gen&#x60; data-convert workflow and test ([#1869](https://github.com/reearth/reearth-flow/pull/1869)) [`c88bf6`](https://github.com/reearth/reearth-flow/commit/c88bf6)
- Added action ImageRasterizer ([#1866](https://github.com/reearth/reearth-flow/pull/1866)) [`fa4aaf`](https://github.com/reearth/reearth-flow/commit/fa4aaf)

#### 🔧 Bug Fixes

- Fix incorrect zip filenames &#x60;_geometric_attributes&#x60; -&gt; &#x60;_dm_geometric_attributes&#x60; ([#1880](https://github.com/reearth/reearth-flow/pull/1880)) [`d1803d`](https://github.com/reearth/reearth-flow/commit/d1803d)
- Fix incremental run edge collection for subworkflow nodes ([#1845](https://github.com/reearth/reearth-flow/pull/1845)) [`05f3fa`](https://github.com/reearth/reearth-flow/commit/05f3fa)
- Remove attribute key sanitization in 3D tiles writer ([#1874](https://github.com/reearth/reearth-flow/pull/1874)) [`c8ddd6`](https://github.com/reearth/reearth-flow/commit/c8ddd6)
- Exclude invalid holes from DEM QC error count to match FME behavior ([#1872](https://github.com/reearth/reearth-flow/pull/1872)) [`9bb3fd`](https://github.com/reearth/reearth-flow/commit/9bb3fd)
- Exclude L-TRAN-02 adjacent surface overlap from error count in tran QC                                                                                ([#1871](https://github.com/reearth/reearth-flow/pull/1871)) [`d22cee`](https://github.com/reearth/reearth-flow/commit/d22cee)

#### 🧪 Testing

- Fix flaky tests ([#1868](https://github.com/reearth/reearth-flow/pull/1868)) [`e96353`](https://github.com/reearth/reearth-flow/commit/e96353)

### ui

#### 🔧 Bug Fixes

- Tabular View DoubleClick Index jumping, Search Filters Truncation, Spotlight Icon Alignment ([#1870](https://github.com/reearth/reearth-flow/pull/1870)) [`ba7087`](https://github.com/reearth/reearth-flow/commit/ba7087)

## 0.1.0-alpha.3 - 2026-01-28

### Misc

#### 🔧 Bug Fixes

- Renamed environment variables of qc-workflows ([#1807](https://github.com/reearth/reearth-flow/pull/1807)) [`d6e9a1`](https://github.com/reearth/reearth-flow/commit/d6e9a1)
- Fixed directrory structure handling for plateau workflows. ([#1799](https://github.com/reearth/reearth-flow/pull/1799)) [`446ae0`](https://github.com/reearth/reearth-flow/commit/446ae0)

#### Miscellaneous Tasks

- Upgrade MongoDB version to 7-jammy in CI and Docker configurations ([#1861](https://github.com/reearth/reearth-flow/pull/1861)) [`add307`](https://github.com/reearth/reearth-flow/commit/add307)

#### 

- Vv0.1.0 [`e3afc3`](https://github.com/reearth/reearth-flow/commit/e3afc3)

### api

#### 🔧 Bug Fixes

- Asset list sorting via pagination parameters not applied correctly ([#1827](https://github.com/reearth/reearth-flow/pull/1827)) [`f11f40`](https://github.com/reearth/reearth-flow/commit/f11f40)

### api, subscriber

#### 🚀 Features

- Add comprehensive health check endpoint ([#1830](https://github.com/reearth/reearth-flow/pull/1830)) [`1d1efa`](https://github.com/reearth/reearth-flow/commit/1d1efa)

### engine

#### 🚀 Features

- Add ubld data-convert workflow and fix lod4 geometry parsing ([#1860](https://github.com/reearth/reearth-flow/pull/1860)) [`a68ee0`](https://github.com/reearth/reearth-flow/commit/a68ee0)
- Finalize WTR (WaterBody) quality check workflow implementation ([#1862](https://github.com/reearth/reearth-flow/pull/1862)) [`fc01ce`](https://github.com/reearth/reearth-flow/commit/fc01ce)
- Fix output file names for 06-fld qc workflow ([#1856](https://github.com/reearth/reearth-flow/pull/1856)) [`80b3a2`](https://github.com/reearth/reearth-flow/commit/80b3a2)
- Implement 05-fld data-convert workflow (finish) ([#1850](https://github.com/reearth/reearth-flow/pull/1850)) [`dde0bd`](https://github.com/reearth/reearth-flow/commit/dde0bd)
- Implement &#x60;05-fld&#x60; data-convert workflow (fld part) ([#1846](https://github.com/reearth/reearth-flow/pull/1846)) [`a48217`](https://github.com/reearth/reearth-flow/commit/a48217)
- Add support for PLATEAU v5 ([#1847](https://github.com/reearth/reearth-flow/pull/1847)) [`bfa88d`](https://github.com/reearth/reearth-flow/commit/bfa88d)
- Add wtr quality-check workflow ([#1838](https://github.com/reearth/reearth-flow/pull/1838)) [`3748e7`](https://github.com/reearth/reearth-flow/commit/3748e7)
- Implement average color test and fix material parsing ([#1831](https://github.com/reearth/reearth-flow/pull/1831)) [`6fe6ea`](https://github.com/reearth/reearth-flow/commit/6fe6ea)
- Ray intersector implemented ([#1825](https://github.com/reearth/reearth-flow/pull/1825)) [`6823f3`](https://github.com/reearth/reearth-flow/commit/6823f3)
- Implement data-convert &#x60;10-wtr&#x60; workflow and update testing framework ([#1824](https://github.com/reearth/reearth-flow/pull/1824)) [`cf1f32`](https://github.com/reearth/reearth-flow/commit/cf1f32)
- Refactor HTTPCaller action to enhance configuration options and response handling ([#1822](https://github.com/reearth/reearth-flow/pull/1822)) [`6200ef`](https://github.com/reearth/reearth-flow/commit/6200ef)
- Upgrade MVT metadata.json to tilejson.json ([#1811](https://github.com/reearth/reearth-flow/pull/1811)) [`b26fb4`](https://github.com/reearth/reearth-flow/commit/b26fb4)
- Introduce previous-artifacts&#x2F; for incremental runs ([#1797](https://github.com/reearth/reearth-flow/pull/1797)) [`acba29`](https://github.com/reearth/reearth-flow/commit/acba29)
- Add 3D Tiles output for cons and MVT output for brid (DmGeometricAttribute) ([#1803](https://github.com/reearth/reearth-flow/pull/1803)) [`dbc9dc`](https://github.com/reearth/reearth-flow/commit/dbc9dc)
- Feature&#x2F;extending plateau data to surface ([#1798](https://github.com/reearth/reearth-flow/pull/1798)) [`a617cb`](https://github.com/reearth/reearth-flow/commit/a617cb)

#### 🔧 Bug Fixes

- Engine mem leak in eval_expr fixed ([#1859](https://github.com/reearth/reearth-flow/pull/1859)) [`a35309`](https://github.com/reearth/reearth-flow/commit/a35309)
- Update nusamai-citygml deps to fix trk parsing ([#1851](https://github.com/reearth/reearth-flow/pull/1851)) [`5409bd`](https://github.com/reearth/reearth-flow/commit/5409bd)
- Changed plateau ds handling from fallback to copy ([#1849](https://github.com/reearth/reearth-flow/pull/1849)) [`29325f`](https://github.com/reearth/reearth-flow/commit/29325f)
- Plateau result aggregation ([#1842](https://github.com/reearth/reearth-flow/pull/1842)) [`682ee4`](https://github.com/reearth/reearth-flow/commit/682ee4)
- Fix building data-convert workflow and add test ([#1841](https://github.com/reearth/reearth-flow/pull/1841)) [`c07084`](https://github.com/reearth/reearth-flow/commit/c07084)
- Handle TEMP_ARTIFACT_DIRECTORY change ([#1840](https://github.com/reearth/reearth-flow/pull/1840)) [`e560b8`](https://github.com/reearth/reearth-flow/commit/e560b8)
- Workflow tests made more flexible ([#1829](https://github.com/reearth/reearth-flow/pull/1829)) [`6d324d`](https://github.com/reearth/reearth-flow/commit/6d324d)
- Unique temp folder creation when FLOW_RUNTIME_JOB_TEMP_ARTIFACT_DIRECTORY is set ([#1832](https://github.com/reearth/reearth-flow/pull/1832)) [`f84950`](https://github.com/reearth/reearth-flow/commit/f84950)
- Handle backslash path separator in zip decompressor ([#1826](https://github.com/reearth/reearth-flow/pull/1826)) [`d3ff7b`](https://github.com/reearth/reearth-flow/commit/d3ff7b)
- Use job-scoped workerArtifactPath as fallback ([#1821](https://github.com/reearth/reearth-flow/pull/1821)) [`d0b965`](https://github.com/reearth/reearth-flow/commit/d0b965)
- Add gml:curveMembers support and update workflows ([#1815](https://github.com/reearth/reearth-flow/pull/1815)) [`766cc5`](https://github.com/reearth/reearth-flow/commit/766cc5)
- Revert downgrades introduced in [#1816](https://github.com/reearth/reearth-flow/pull/1816) [`0d82de`](https://github.com/reearth/reearth-flow/commit/0d82de)
- Incremental workflow runs(Use the copied data to run only from start_node_id onward) ([#1809](https://github.com/reearth/reearth-flow/pull/1809)) [`bd5a4f`](https://github.com/reearth/reearth-flow/commit/bd5a4f)
- HTTPCaller runtime with lazy client initialization ([#1816](https://github.com/reearth/reearth-flow/pull/1816)) [`79241e`](https://github.com/reearth/reearth-flow/commit/79241e)
- Make workflow environment backward compatible ([#1808](https://github.com/reearth/reearth-flow/pull/1808)) [`28d856`](https://github.com/reearth/reearth-flow/commit/28d856)
- Gltf writer fixes for cesium rendering ([#1801](https://github.com/reearth/reearth-flow/pull/1801)) [`a3cfff`](https://github.com/reearth/reearth-flow/commit/a3cfff)
- Fix download_remote_tree for Introduce previous-artifacts ([#1805](https://github.com/reearth/reearth-flow/pull/1805)) [`af6b3a`](https://github.com/reearth/reearth-flow/commit/af6b3a)
- Separately zip codelists&#x2F;schemas for tiles test ([#1800](https://github.com/reearth/reearth-flow/pull/1800)) [`1dfe31`](https://github.com/reearth/reearth-flow/commit/1dfe31)

#### Miscellaneous Tasks

- Add 05-fld as a target to the generate-examples-cms-workflow task in Makefile.toml. ([#1802](https://github.com/reearth/reearth-flow/pull/1802)) [`300c07`](https://github.com/reearth/reearth-flow/commit/300c07)

### ui

#### 🚀 Features

- Added saving when a debug run is run [FLOW-FE-355] ([#1854](https://github.com/reearth/reearth-flow/pull/1854)) [`ba7b85`](https://github.com/reearth/reearth-flow/commit/ba7b85)
- Run From Selected Node Debug Run [FLOW-FE-368-PHASE-1] ([#1834](https://github.com/reearth/reearth-flow/pull/1834)) [`2f0c09`](https://github.com/reearth/reearth-flow/commit/2f0c09)
- Add advanced search filtering to search canvas [FLOW-FE-332-PHASE-2] ([#1812](https://github.com/reearth/reearth-flow/pull/1812)) [`72c00e`](https://github.com/reearth/reearth-flow/commit/72c00e)
- Added intermediate data url selection to feature details page [FLOW-FE-343] ([#1810](https://github.com/reearth/reearth-flow/pull/1810)) [`22d304`](https://github.com/reearth/reearth-flow/commit/22d304)
- Search Canvas Phase 1 [FLOW-FE-332] ([#1806](https://github.com/reearth/reearth-flow/pull/1806)) [`966db7`](https://github.com/reearth/reearth-flow/commit/966db7)
- Multiple theme support [FLOW-FE-169] ([#1525](https://github.com/reearth/reearth-flow/pull/1525)) [`f490d6`](https://github.com/reearth/reearth-flow/commit/f490d6)
- Be able to change default values for workflow variables for debug runs if available [FLOW-FE-360] ([#1782](https://github.com/reearth/reearth-flow/pull/1782)) [`7f8c8a`](https://github.com/reearth/reearth-flow/commit/7f8c8a)

#### 🔧 Bug Fixes

- Formatting in package.json [`9cee65`](https://github.com/reearth/reearth-flow/commit/9cee65)
- Use default edge port for undefined target and source handles ([#1863](https://github.com/reearth/reearth-flow/pull/1863)) [`eb833c`](https://github.com/reearth/reearth-flow/commit/eb833c)
- Improve virtualized table scrolling behavior and item visibility check [FLOW-FE-375] ([#1843](https://github.com/reearth/reearth-flow/pull/1843)) [`465179`](https://github.com/reearth/reearth-flow/commit/465179)
- Add collapsible for object and arrays in feature details [FLOW-FE-376] ([#1848](https://github.com/reearth/reearth-flow/pull/1848)) [`141484`](https://github.com/reearth/reearth-flow/commit/141484)
- Add onSelectedFeature prop and enhance Cesium viewer interaction [FLOW-FE-349] ([#1839](https://github.com/reearth/reearth-flow/pull/1839)) [`0140c4`](https://github.com/reearth/reearth-flow/commit/0140c4)
- Add check for defaultValue change for workflow variables [FLOW-FE-371] ([#1836](https://github.com/reearth/reearth-flow/pull/1836)) [`e48afa`](https://github.com/reearth/reearth-flow/commit/e48afa)
- Remove failed job status checks for intermediate data fetching [FLOW-FE-363] ([#1823](https://github.com/reearth/reearth-flow/pull/1823)) [`0090ab`](https://github.com/reearth/reearth-flow/commit/0090ab)
- Set debugRunStarted as false when stopping debug run ([#1819](https://github.com/reearth/reearth-flow/pull/1819)) [`69cf35`](https://github.com/reearth/reearth-flow/commit/69cf35)
- Adjust positioning of search bar in OverlayUI component ([#1813](https://github.com/reearth/reearth-flow/pull/1813)) [`407cad`](https://github.com/reearth/reearth-flow/commit/407cad)

#### Miscellaneous Tasks

- Up version to 0.1.0-alpha.3 [`25156f`](https://github.com/reearth/reearth-flow/commit/25156f)
- Update tanstack router and query [FLOW-FE-370] ([#1828](https://github.com/reearth/reearth-flow/pull/1828)) [`6cfd43`](https://github.com/reearth/reearth-flow/commit/6cfd43)
- Jan 2026 updated dependencies [FLOW-FE-342] ([#1817](https://github.com/reearth/reearth-flow/pull/1817)) [`32a0df`](https://github.com/reearth/reearth-flow/commit/32a0df)

### websocket

#### 🔧 Bug Fixes

- Add getLatestSnapshot handler ([#1865](https://github.com/reearth/reearth-flow/pull/1865)) [`53e4a6`](https://github.com/reearth/reearth-flow/commit/53e4a6)
- Resolve transact_mut deadlock in save_snapshot ([#1852](https://github.com/reearth/reearth-flow/pull/1852)) [`ec51dd`](https://github.com/reearth/reearth-flow/commit/ec51dd)

#### Miscellaneous Tasks

- Revert debug logs for manual save of project broken ([#1858](https://github.com/reearth/reearth-flow/pull/1858)) [`004b96`](https://github.com/reearth/reearth-flow/commit/004b96)
- Add Redis stream type metrics logging to aid snapshot debugging ([#1855](https://github.com/reearth/reearth-flow/pull/1855)) [`b4f62f`](https://github.com/reearth/reearth-flow/commit/b4f62f)
- Add debug logs for Manual save of Project broken ([#1833](https://github.com/reearth/reearth-flow/pull/1833)) [`73a9af`](https://github.com/reearth/reearth-flow/commit/73a9af)

### 

#### 🔧 Bug Fixes

- Renamed environment variables of qc-workflows ([#1807](https://github.com/reearth/reearth-flow/pull/1807)) [`d6e9a1`](https://github.com/reearth/reearth-flow/commit/d6e9a1)
- Fixed directrory structure handling for plateau workflows. ([#1799](https://github.com/reearth/reearth-flow/pull/1799)) [`446ae0`](https://github.com/reearth/reearth-flow/commit/446ae0)

#### Miscellaneous Tasks

- Upgrade MongoDB version to 7-jammy in CI and Docker configurations ([#1861](https://github.com/reearth/reearth-flow/pull/1861)) [`add307`](https://github.com/reearth/reearth-flow/commit/add307)

#### 

- Vv0.1.0 [`e3afc3`](https://github.com/reearth/reearth-flow/commit/e3afc3)

## 0.1.0 - 2026-02-17

### api

#### 🔧 Bug Fixes

- Switch Flow to the shared GraphQL client ([#1894](https://github.com/reearth/reearth-flow/pull/1894)) [`78d73d`](https://github.com/reearth/reearth-flow/commit/78d73d)

### api,subsucriber

#### 🔧 Bug Fixes

- Upgrade go version ([#1923](https://github.com/reearth/reearth-flow/pull/1923)) [`c9559c`](https://github.com/reearth/reearth-flow/commit/c9559c)

### engine

#### 🚀 Features

- Solar potential workflow ([#1924](https://github.com/reearth/reearth-flow/pull/1924)) [`0cf980`](https://github.com/reearth/reearth-flow/commit/0cf980)
- Add PLATEAU4 quality check workflow for OtherConstruction (cons) ([#1919](https://github.com/reearth/reearth-flow/pull/1919)) [`5ac614`](https://github.com/reearth/reearth-flow/commit/5ac614)
- Replace libxml DOM parsing with pure Rust streaming XML processing ([#1912](https://github.com/reearth/reearth-flow/pull/1912)) [`166166`](https://github.com/reearth/reearth-flow/commit/166166)
- Center point replacer properly implemented ([#1913](https://github.com/reearth/reearth-flow/pull/1913)) [`dd92db`](https://github.com/reearth/reearth-flow/commit/dd92db)

#### 🔧 Bug Fixes

- Fix XML fragmenter producing corrupted output for UTF-8 BOM input ([#1922](https://github.com/reearth/reearth-flow/pull/1922)) [`8e8ea7`](https://github.com/reearth/reearth-flow/commit/8e8ea7)
- Interior overlap false positive ([#1920](https://github.com/reearth/reearth-flow/pull/1920)) [`830a82`](https://github.com/reearth/reearth-flow/commit/830a82)
- Fix tileset.json properties order and set rank_code&#x2F;rankOrg_code to number type ([#1917](https://github.com/reearth/reearth-flow/pull/1917)) [`f36739`](https://github.com/reearth/reearth-flow/commit/f36739)
- Fix fld cesium tileset naming ([#1914](https://github.com/reearth/reearth-flow/pull/1914)) [`c81a8a`](https://github.com/reearth/reearth-flow/commit/c81a8a)

#### Miscellaneous Tasks

- Clean up unused XML schemas, libxml2 dependency ([#1918](https://github.com/reearth/reearth-flow/pull/1918)) [`c63f32`](https://github.com/reearth/reearth-flow/commit/c63f32)

### ui

#### 🔧 Bug Fixes

- Some expressions not seen as expressions ([#1921](https://github.com/reearth/reearth-flow/pull/1921)) [`b90097`](https://github.com/reearth/reearth-flow/commit/b90097)

## 0.1.0-alpha.2 - 2025-12-24

### Server

#### Miscellaneous Tasks

- Update reearthx to latest version ([#1698](https://github.com/reearth/reearth-flow/pull/1698)) [`7e4b99`](https://github.com/reearth/reearth-flow/commit/7e4b99)

### Misc

#### 🔧 Bug Fixes

- Integrated quality-check common workflow to the dedicated workflow for each feature type ([#1788](https://github.com/reearth/reearth-flow/pull/1788)) [`ddb2d9`](https://github.com/reearth/reearth-flow/commit/ddb2d9)

#### Miscellaneous Tasks

- Update CODEOWNERS to include new paths and owners [`55e06c`](https://github.com/reearth/reearth-flow/commit/55e06c)

#### 

- Modify CODEOWNERS to add new code owners ([#1774](https://github.com/reearth/reearth-flow/pull/1774)) [`0825b5`](https://github.com/reearth/reearth-flow/commit/0825b5)

### api

#### 🚀 Features

- Add Worker_FeatureWriterDisable configuration option ([#1769](https://github.com/reearth/reearth-flow/pull/1769)) [`8eb972`](https://github.com/reearth/reearth-flow/commit/8eb972)
- Enhance API documentation and add Swagger support ([#1749](https://github.com/reearth/reearth-flow/pull/1749)) [`d74745`](https://github.com/reearth/reearth-flow/commit/d74745)
- Add support for configurable batch size in API server ([#1733](https://github.com/reearth/reearth-flow/pull/1733)) [`07213f`](https://github.com/reearth/reearth-flow/commit/07213f)
- Switch variables to a typed shape[FLOW-BE-258] ([#1657](https://github.com/reearth/reearth-flow/pull/1657)) [`e9a484`](https://github.com/reearth/reearth-flow/commit/e9a484)

#### 🔧 Bug Fixes

- Notify after after completion handling in checkJobStatus ([#1766](https://github.com/reearth/reearth-flow/pull/1766)) [`dddd05`](https://github.com/reearth/reearth-flow/commit/dddd05)
- Trigger.lastTriggered isn&[#39](https://github.com/reearth/reearth-flow/pull/39);t updated[FLOW-BE-274] ([#1700](https://github.com/reearth/reearth-flow/pull/1700)) [`73fad4`](https://github.com/reearth/reearth-flow/commit/73fad4)
- Dockerfile go version ([#1697](https://github.com/reearth/reearth-flow/pull/1697)) [`4a0d07`](https://github.com/reearth/reearth-flow/commit/4a0d07)

#### ✨ Refactor

- Update WorkerConfig GraphQL types and remove workspaceId input ([#1764](https://github.com/reearth/reearth-flow/pull/1764)) [`43183f`](https://github.com/reearth/reearth-flow/commit/43183f)
- Reorganize struct fields and improve consistency across various models ([#1717](https://github.com/reearth/reearth-flow/pull/1717)) [`d07903`](https://github.com/reearth/reearth-flow/commit/d07903)

#### Miscellaneous Tasks

- Organize type declarations and clean up whitespace in multiple files ([#1617](https://github.com/reearth/reearth-flow/pull/1617)) [`3f12fc`](https://github.com/reearth/reearth-flow/commit/3f12fc)
- Update golangci-lint configuration to enable govet and fieldalignment checks ([#1730](https://github.com/reearth/reearth-flow/pull/1730)) [`c2ebc0`](https://github.com/reearth/reearth-flow/commit/c2ebc0)

### api&#x2F;engine

#### 🚀 Features

- Copy previous intermediate data into another directory ([#1734](https://github.com/reearth/reearth-flow/pull/1734)) [`cbf517`](https://github.com/reearth/reearth-flow/commit/cbf517)
- Incremental workflow runs(Add inputs and log them) ([#1729](https://github.com/reearth/reearth-flow/pull/1729)) [`fee6e7`](https://github.com/reearth/reearth-flow/commit/fee6e7)

#### 🔧 Bug Fixes

- Add incremental logic to worker and fix workflowCmmand ([#1759](https://github.com/reearth/reearth-flow/pull/1759)) [`226061`](https://github.com/reearth/reearth-flow/commit/226061)
- Fix Trigger.enabled schema [FLOW-BE-258] ([#1747](https://github.com/reearth/reearth-flow/pull/1747)) [`69d019`](https://github.com/reearth/reearth-flow/commit/69d019)

### api&#x2F;ui

#### 🔧 Bug Fixes

- Change role from uppercase to lowercase ([#1772](https://github.com/reearth/reearth-flow/pull/1772)) [`68f0b0`](https://github.com/reearth/reearth-flow/commit/68f0b0)

### bldg

#### 🔧 Bug Fixes

- Quality-check surface validations ([#1760](https://github.com/reearth/reearth-flow/pull/1760)) [`34fd4c`](https://github.com/reearth/reearth-flow/commit/34fd4c)

### chore

#### 🔧 Bug Fixes

- Update react and react-dom to version 19.2.3 ([#1761](https://github.com/reearth/reearth-flow/pull/1761)) [`19a92a`](https://github.com/reearth/reearth-flow/commit/19a92a)
- December 2025 Dependencies Updates ([#1714](https://github.com/reearth/reearth-flow/pull/1714)) [`9b7b3e`](https://github.com/reearth/reearth-flow/commit/9b7b3e)

### docs

#### 🚀 Features

- Update CLAUDE.md files for Engine, Server, and UI components with detailed guidance and integration points ([#1746](https://github.com/reearth/reearth-flow/pull/1746)) [`d3d1fe`](https://github.com/reearth/reearth-flow/commit/d3d1fe)

### engine

#### 🚀 Features

- Add attributes for various water body types in flatten_attributes.json ([#1796](https://github.com/reearth/reearth-flow/pull/1796)) [`486678`](https://github.com/reearth/reearth-flow/commit/486678)
- Complete 03-frn-veg data-convert workflow ([#1793](https://github.com/reearth/reearth-flow/pull/1793)) [`7b4db2`](https://github.com/reearth/reearth-flow/commit/7b4db2)
- Add data conversion workflow for PLATEAU4 bridge (brid) ([#1780](https://github.com/reearth/reearth-flow/pull/1780)) [`d01f5b`](https://github.com/reearth/reearth-flow/commit/d01f5b)
- Update plateau-data-to-surface use smaller citygml file ([#1781](https://github.com/reearth/reearth-flow/pull/1781)) [`ca9bb4`](https://github.com/reearth/reearth-flow/commit/ca9bb4)
- Implement 3D tiles output for city furniture data-convert workflow and fixes ([#1771](https://github.com/reearth/reearth-flow/pull/1771)) [`108786`](https://github.com/reearth/reearth-flow/commit/108786)
- Solar project plateau data workflow ([#1763](https://github.com/reearth/reearth-flow/pull/1763)) [`01bef5`](https://github.com/reearth/reearth-flow/commit/01bef5)
- Add 04-luse-lsld data conversion workflow and tests ([#1745](https://github.com/reearth/reearth-flow/pull/1745)) [`44801b`](https://github.com/reearth/reearth-flow/commit/44801b)
- Add solar energy compute workflow ([#1742](https://github.com/reearth/reearth-flow/pull/1742)) [`997480`](https://github.com/reearth/reearth-flow/commit/997480)
- Add solar energy compute workflow ([#1743](https://github.com/reearth/reearth-flow/pull/1743)) [`fe37d9`](https://github.com/reearth/reearth-flow/commit/fe37d9)
- Implement 3D geometry statistics test ([#1738](https://github.com/reearth/reearth-flow/pull/1738)) [`04f878`](https://github.com/reearth/reearth-flow/commit/04f878)
- Enhance CityGML writer with GML ID generation and update workflow action ([#1723](https://github.com/reearth/reearth-flow/pull/1723)) [`be23f7`](https://github.com/reearth/reearth-flow/commit/be23f7)
- Reimplement &#x60;plateau-tiles-test&#x60; in Rust ([#1718](https://github.com/reearth/reearth-flow/pull/1718)) [`cf9864`](https://github.com/reearth/reearth-flow/commit/cf9864)
- Add CityGML 2.0 writer ([#1707](https://github.com/reearth/reearth-flow/pull/1707)) [`349446`](https://github.com/reearth/reearth-flow/commit/349446)
- Implement JSON output for &#x60;06-area-urf&#x60; workflow and handle JSON file testing ([#1704](https://github.com/reearth/reearth-flow/pull/1704)) [`705396`](https://github.com/reearth/reearth-flow/commit/705396)
- Implement GeoPackage Writer Action ([#1683](https://github.com/reearth/reearth-flow/pull/1683)) [`a580d6`](https://github.com/reearth/reearth-flow/commit/a580d6)
- Implement &#x60;06-area-urf&#x60; workflow and update &#x60;plateau-tiles-test&#x60; layout ([#1699](https://github.com/reearth/reearth-flow/pull/1699)) [`2b9afb`](https://github.com/reearth/reearth-flow/commit/2b9afb)

#### 🔧 Bug Fixes

- Zip tilesets in data-convert workflows and fix tests ([#1791](https://github.com/reearth/reearth-flow/pull/1791)) [`4fc1f9`](https://github.com/reearth/reearth-flow/commit/4fc1f9)
- Copy prev-feature-store from GCS ([#1785](https://github.com/reearth/reearth-flow/pull/1785)) [`bdf3f6`](https://github.com/reearth/reearth-flow/commit/bdf3f6)
- Fix setup_job_directory key ([#1783](https://github.com/reearth/reearth-flow/pull/1783)) [`63f4d1`](https://github.com/reearth/reearth-flow/commit/63f4d1)
- Qc dem related bug fixes ([#1777](https://github.com/reearth/reearth-flow/pull/1777)) [`86f5b8`](https://github.com/reearth/reearth-flow/commit/86f5b8)
- Planarity filter ([#1768](https://github.com/reearth/reearth-flow/pull/1768)) [`4654d2`](https://github.com/reearth/reearth-flow/commit/4654d2)
- Add source intermediate data logic to SinkNode ([#1762](https://github.com/reearth/reearth-flow/pull/1762)) [`f9fe17`](https://github.com/reearth/reearth-flow/commit/f9fe17)
- Fix atlas wrapping and refactor atlas building ([#1752](https://github.com/reearth/reearth-flow/pull/1752)) [`ff219d`](https://github.com/reearth/reearth-flow/commit/ff219d)
- Fix workflows by improved 3D tiles attribute test ([#1732](https://github.com/reearth/reearth-flow/pull/1732)) [`d6a4ee`](https://github.com/reearth/reearth-flow/commit/d6a4ee)
- Fix data-convert &#x60;06-area-urf&#x60; workflow for udx&#x2F;area data ([#1722](https://github.com/reearth/reearth-flow/pull/1722)) [`71d725`](https://github.com/reearth/reearth-flow/commit/71d725)
- Add plateau-tiles-test to Dockerfiles ([#1720](https://github.com/reearth/reearth-flow/pull/1720)) [`1ccc3c`](https://github.com/reearth/reearth-flow/commit/1ccc3c)
- Fixed memory overflow issue  ([#1710](https://github.com/reearth/reearth-flow/pull/1710)) [`6dcf83`](https://github.com/reearth/reearth-flow/commit/6dcf83)
- Fix attributes for data conversion workflow (bldg) ([#1703](https://github.com/reearth/reearth-flow/pull/1703)) [`52f9ec`](https://github.com/reearth/reearth-flow/commit/52f9ec)

#### ✨ Refactor

- Use snake_case for variables in Rhai scripts ([#1751](https://github.com/reearth/reearth-flow/pull/1751)) [`ce68ed`](https://github.com/reearth/reearth-flow/commit/ce68ed)
- Reorganize test commands in Makefile.toml ([#1705](https://github.com/reearth/reearth-flow/pull/1705)) [`5d7f52`](https://github.com/reearth/reearth-flow/commit/5d7f52)

#### 🧪 Testing

- Add comprehensive tests for decompressing 7z archives and handling entries ([#1612](https://github.com/reearth/reearth-flow/pull/1612)) [`32dbfc`](https://github.com/reearth/reearth-flow/commit/32dbfc)

### subscriber

#### 🚀 Features

- Integrate OpenTelemetry for enhanced telemetry and tracing support ([#1715](https://github.com/reearth/reearth-flow/pull/1715)) [`89891c`](https://github.com/reearth/reearth-flow/commit/89891c)

#### 🔧 Bug Fixes

- Implement HTTP server with health check and status endpoint ([#1758](https://github.com/reearth/reearth-flow/pull/1758)) [`7983ac`](https://github.com/reearth/reearth-flow/commit/7983ac)
- Update OpenTelemetry dependencies to v1.39.0 and adjust semconv import in subscription and telemetry files ([#1750](https://github.com/reearth/reearth-flow/pull/1750)) [`982eac`](https://github.com/reearth/reearth-flow/commit/982eac)
- Subscriber Cluud Run revision is failing ([#1754](https://github.com/reearth/reearth-flow/pull/1754)) [`bf2762`](https://github.com/reearth/reearth-flow/commit/bf2762)

### ui

#### 🚀 Features

- Enhance project duplication with workflow variable support ([#1775](https://github.com/reearth/reearth-flow/pull/1775)) [`bef303`](https://github.com/reearth/reearth-flow/commit/bef303)
- Add intermediate data to subworkflows [FLOW-FE-336] ([#1770](https://github.com/reearth/reearth-flow/pull/1770)) [`b51a63`](https://github.com/reearth/reearth-flow/commit/b51a63)
- Admin panel for batch configuration [FLOW-FE-305] ([#1767](https://github.com/reearth/reearth-flow/pull/1767)) [`3f4621`](https://github.com/reearth/reearth-flow/commit/3f4621)
- Allow collaborators the option to join in on a debug run [FLOW-FE-334] ([#1712](https://github.com/reearth/reearth-flow/pull/1712)) [`94b0fe`](https://github.com/reearth/reearth-flow/commit/94b0fe)
- Add enable to triggers [FLOW-FE-347] ([#1741](https://github.com/reearth/reearth-flow/pull/1741)) [`945db4`](https://github.com/reearth/reearth-flow/commit/945db4)
- Enhance TableViewer with feature ID mapping and detail handling [FLOW-FE-325] ([#1678](https://github.com/reearth/reearth-flow/pull/1678)) [`a8a937`](https://github.com/reearth/reearth-flow/commit/a8a937)
- Handle &[#39](https://github.com/reearth/reearth-flow/pull/39);none&[#39](https://github.com/reearth/reearth-flow/pull/39); geometry case in intermediateDataTransform [FLOW-FE-327] ([#1693](https://github.com/reearth/reearth-flow/pull/1693)) [`4a831f`](https://github.com/reearth/reearth-flow/commit/4a831f)

#### 🔧 Bug Fixes

- Selected intermediate data falling back to first in the list after any are deselected and add easier deselection ([#1787](https://github.com/reearth/reearth-flow/pull/1787)) [`96fec8`](https://github.com/reearth/reearth-flow/commit/96fec8)
- Refactor of Assets Hooks [FLOW-FE-362] ([#1794](https://github.com/reearth/reearth-flow/pull/1794)) [`ee52b8`](https://github.com/reearth/reearth-flow/commit/ee52b8)
- Add z-index to icons in DefaultEdge component [FLOW-FE-351] ([#1786](https://github.com/reearth/reearth-flow/pull/1786)) [`eef80c`](https://github.com/reearth/reearth-flow/commit/eef80c)
- File extension is being added with name on asset download [FLOW-FE-345] ([#1790](https://github.com/reearth/reearth-flow/pull/1790)) [`eefc95`](https://github.com/reearth/reearth-flow/commit/eefc95)
- Long Port Names are being Clipped [FLOW-FE-353] ([#1779](https://github.com/reearth/reearth-flow/pull/1779)) [`169c94`](https://github.com/reearth/reearth-flow/commit/169c94)
- Add workflow variables to Shared Canvas [FLOW-FE-359] ([#1778](https://github.com/reearth/reearth-flow/pull/1778)) [`dad64e`](https://github.com/reearth/reearth-flow/commit/dad64e)
- Change from Project Variables to Workflow Variables (CODE) [FLOW-FE-316] ([#1773](https://github.com/reearth/reearth-flow/pull/1773)) [`eee3e9`](https://github.com/reearth/reearth-flow/commit/eee3e9)
- Correctly parse number values as floats and remove ordering [FLOW-FE-348] ([#1757](https://github.com/reearth/reearth-flow/pull/1757)) [`bdbd7c`](https://github.com/reearth/reearth-flow/commit/bdbd7c)
- Hide 2D or 3D previews if no supported geometry types [FLOW-FE-329] ([#1695](https://github.com/reearth/reearth-flow/pull/1695)) [`04c47a`](https://github.com/reearth/reearth-flow/commit/04c47a)
- Trigger variables to use typed values [FLOW-FE-344] ([#1721](https://github.com/reearth/reearth-flow/pull/1721)) [`26edad`](https://github.com/reearth/reearth-flow/commit/26edad)
- Improve position and measured handling to prevent null values [FLOW-FE-340] ([#1706](https://github.com/reearth/reearth-flow/pull/1706)) [`292d5e`](https://github.com/reearth/reearth-flow/commit/292d5e)
- Set minZoom in React Flow to be more lenient [FLOW-FE-331] ([#1702](https://github.com/reearth/reearth-flow/pull/1702)) [`10ba59`](https://github.com/reearth/reearth-flow/commit/10ba59)
- Removed intermediate data from showing in version history canvas [FLOW-FE-330] ([#1701](https://github.com/reearth/reearth-flow/pull/1701)) [`b06c79`](https://github.com/reearth/reearth-flow/commit/b06c79)
- Added loading skeleton for asset upload ([#1696](https://github.com/reearth/reearth-flow/pull/1696)) [`d4af8d`](https://github.com/reearth/reearth-flow/commit/d4af8d)
- Added support for cms assets that have multiple values [FLOW-FE-322] ([#1667](https://github.com/reearth/reearth-flow/pull/1667)) [`ac17a4`](https://github.com/reearth/reearth-flow/commit/ac17a4)

#### Miscellaneous Tasks

- Add missing space in package.json file [`101173`](https://github.com/reearth/reearth-flow/commit/101173)
- Bump version [`225390`](https://github.com/reearth/reearth-flow/commit/225390)
- Update GraphQL types for RunProjectInput ([#1755](https://github.com/reearth/reearth-flow/pull/1755)) [`baa03e`](https://github.com/reearth/reearth-flow/commit/baa03e)

### websocket

#### 🚀 Features

- Add timeout for GCP authorizer initialization to prevent blocking ([#1776](https://github.com/reearth/reearth-flow/pull/1776)) [`1c4a1b`](https://github.com/reearth/reearth-flow/commit/1c4a1b)
- Integrate OpenTelemetry for enhanced tracing support ([#1685](https://github.com/reearth/reearth-flow/pull/1685)) [`5515e0`](https://github.com/reearth/reearth-flow/commit/5515e0)

#### 🔧 Bug Fixes

- Integrate OpenTelemetry support with local OTLP configuration ([#1792](https://github.com/reearth/reearth-flow/pull/1792)) [`fce3d2`](https://github.com/reearth/reearth-flow/commit/fce3d2)

### 

#### 🔧 Bug Fixes

- Integrated quality-check common workflow to the dedicated workflow for each feature type ([#1788](https://github.com/reearth/reearth-flow/pull/1788)) [`ddb2d9`](https://github.com/reearth/reearth-flow/commit/ddb2d9)

#### Miscellaneous Tasks

- Update CODEOWNERS to include new paths and owners [`55e06c`](https://github.com/reearth/reearth-flow/commit/55e06c)

#### 

- Modify CODEOWNERS to add new code owners ([#1774](https://github.com/reearth/reearth-flow/pull/1774)) [`0825b5`](https://github.com/reearth/reearth-flow/commit/0825b5)

## 0.1.0-alpha.1 - 2025-11-28

### Server

#### 🚀 Features

- Replace user management for the verify and password-reset [FLOW-BE-191] ([#1449](https://github.com/reearth/reearth-flow/pull/1449)) [`df2791`](https://github.com/reearth/reearth-flow/commit/df2791)
- Replace user management for &#x2F;api&#x2F;signup [FLOW-BE-191] ([#1448](https://github.com/reearth/reearth-flow/pull/1448)) [`10eacf`](https://github.com/reearth/reearth-flow/commit/10eacf)
- Remove reearthx.usecase of user and workspace from gql.adapter [FLOW-BE-191] ([#1442](https://github.com/reearth/reearth-flow/pull/1442)) [`d92d86`](https://github.com/reearth/reearth-flow/commit/d92d86)
- Replace user management to accounts for Signup [FLOW-BE-191] ([#1392](https://github.com/reearth/reearth-flow/pull/1392)) [`094685`](https://github.com/reearth/reearth-flow/commit/094685)
- Make Job in-process singleton [FLOW-BE-171] ([#1416](https://github.com/reearth/reearth-flow/pull/1416)) [`d9fc99`](https://github.com/reearth/reearth-flow/commit/d9fc99)
- Replace user management to accounts for GetWorkspaceByID [FLOW-BE-191] ([#1344](https://github.com/reearth/reearth-flow/pull/1344)) [`e3a683`](https://github.com/reearth/reearth-flow/commit/e3a683)
- Replace user management to accounts for getme [FLOW-BE-191] ([#1325](https://github.com/reearth/reearth-flow/pull/1325)) [`efb62c`](https://github.com/reearth/reearth-flow/commit/efb62c)
- Remove unused files and consolidate asset-related logic ([#1272](https://github.com/reearth/reearth-flow/pull/1272)) [`0cc100`](https://github.com/reearth/reearth-flow/commit/0cc100)

#### Miscellaneous Tasks

- Add round trip header for accounts gql[FLOW-BE-273] ([#1658](https://github.com/reearth/reearth-flow/pull/1658)) [`390133`](https://github.com/reearth/reearth-flow/commit/390133)
- Update dependencies for subscriber ([#1474](https://github.com/reearth/reearth-flow/pull/1474)) [`658ece`](https://github.com/reearth/reearth-flow/commit/658ece)
- Remove debug logs for checking job status [FLOW-BE-171] ([#1426](https://github.com/reearth/reearth-flow/pull/1426)) [`e387b9`](https://github.com/reearth/reearth-flow/commit/e387b9)
- Update to latest reearthx [VIZ-1841] ([#1235](https://github.com/reearth/reearth-flow/pull/1235)) [`57b813`](https://github.com/reearth/reearth-flow/commit/57b813)
- Move api to server ([#855](https://github.com/reearth/reearth-flow/pull/855)) [`b2fa97`](https://github.com/reearth/reearth-flow/commit/b2fa97)

### Misc

#### 🚀 Features

- Implement release workflow with semantic versioning [`c84e68`](https://github.com/reearth/reearth-flow/commit/c84e68)
- Add cerbos workflow [FLOW-BE-34] ([#950](https://github.com/reearth/reearth-flow/pull/950)) [`b3cbab`](https://github.com/reearth/reearth-flow/commit/b3cbab)
- Add description to deployment dialog ([#597](https://github.com/reearth/reearth-flow/pull/597)) [`b180e8`](https://github.com/reearth/reearth-flow/commit/b180e8)
- Create deployment ([#512](https://github.com/reearth/reearth-flow/pull/512)) [`005f30`](https://github.com/reearth/reearth-flow/commit/005f30)
- Add error handling for room not found and join error in WebSocket module ([#462](https://github.com/reearth/reearth-flow/pull/462)) [`bb1f3b`](https://github.com/reearth/reearth-flow/commit/bb1f3b)
- Add environment variable for cityGmlPath in worker README ([#257](https://github.com/reearth/reearth-flow/pull/257)) [`d9ac07`](https://github.com/reearth/reearth-flow/commit/d9ac07)
- Add reearth-flow-runtime dependency and Router struct ([#205](https://github.com/reearth/reearth-flow/pull/205)) [`460b24`](https://github.com/reearth/reearth-flow/commit/460b24)
- Modify module names for entity-related code to feature-related code in worker crate ([#168](https://github.com/reearth/reearth-flow/pull/168)) [`a04299`](https://github.com/reearth/reearth-flow/commit/a04299)
- Async trait naming in action module ([#137](https://github.com/reearth/reearth-flow/pull/137)) [`f94948`](https://github.com/reearth/reearth-flow/commit/f94948)
- Add uuid crate and implement par_map function ([#135](https://github.com/reearth/reearth-flow/pull/135)) [`971c7f`](https://github.com/reearth/reearth-flow/commit/971c7f)
- Add JSON support to file reader ([#132](https://github.com/reearth/reearth-flow/pull/132)) [`74671c`](https://github.com/reearth/reearth-flow/commit/74671c)
- Add new test files and update dependencies ([#119](https://github.com/reearth/reearth-flow/pull/119)) [`2baa73`](https://github.com/reearth/reearth-flow/commit/2baa73)
- Add sha2 crate and XmlFragmenter module ([#109](https://github.com/reearth/reearth-flow/pull/109)) [`93eab3`](https://github.com/reearth/reearth-flow/commit/93eab3)
- Add once_cell crate and make some code improvements ([#102](https://github.com/reearth/reearth-flow/pull/102)) [`3525bd`](https://github.com/reearth/reearth-flow/commit/3525bd)
- Add UdxFolderExtractor module and dependencies ([#97](https://github.com/reearth/reearth-flow/pull/97)) [`05c15a`](https://github.com/reearth/reearth-flow/commit/05c15a)
- Add dot command to CLI ([#92](https://github.com/reearth/reearth-flow/pull/92)) [`6cd517`](https://github.com/reearth/reearth-flow/commit/6cd517)
- Update dependencies and add collection module ([#83](https://github.com/reearth/reearth-flow/pull/83)) [`cedd3d`](https://github.com/reearth/reearth-flow/commit/cedd3d)
- Update dependencies and fix code issues ([#77](https://github.com/reearth/reearth-flow/pull/77)) [`ce795c`](https://github.com/reearth/reearth-flow/commit/ce795c)
- Update dependencies and add telemetry support ([#66](https://github.com/reearth/reearth-flow/pull/66)) [`1fcb2e`](https://github.com/reearth/reearth-flow/commit/1fcb2e)
- Add reearth-flow-action-log.workspace dependency ([#56](https://github.com/reearth/reearth-flow/pull/56)) [`cf3379`](https://github.com/reearth/reearth-flow/commit/cf3379)
- Refactor state crate and add dependencies ([#49](https://github.com/reearth/reearth-flow/pull/49)) [`1279ed`](https://github.com/reearth/reearth-flow/commit/1279ed)
- Update dependencies and add new state crate ([#48](https://github.com/reearth/reearth-flow/pull/48)) [`281df5`](https://github.com/reearth/reearth-flow/commit/281df5)
- Refactor storage module and update dependencies ([#47](https://github.com/reearth/reearth-flow/pull/47)) [`dc3bac`](https://github.com/reearth/reearth-flow/commit/dc3bac)
- Add dataframeTransformer action implementation ([#43](https://github.com/reearth/reearth-flow/pull/43)) [`b1ad04`](https://github.com/reearth/reearth-flow/commit/b1ad04)
- Add entity_transformer module and support for TSV format in file_reader and file_writer ([#42](https://github.com/reearth/reearth-flow/pull/42)) [`d7bc04`](https://github.com/reearth/reearth-flow/commit/d7bc04)
- Add color module and colorsys dependency ([#41](https://github.com/reearth/reearth-flow/pull/41)) [`16417d`](https://github.com/reearth/reearth-flow/commit/16417d)
- Add serde module and reearth-flow-common dependency ([#40](https://github.com/reearth/reearth-flow/pull/40)) [`8930d4`](https://github.com/reearth/reearth-flow/commit/8930d4)
- Add rayon crate and use parallel processing for attribute filtering ([#38](https://github.com/reearth/reearth-flow/pull/38)) [`f7f1e0`](https://github.com/reearth/reearth-flow/commit/f7f1e0)
- Add attributeAggregator action and implement partial ordering for ActionValue ([#36](https://github.com/reearth/reearth-flow/pull/36)) [`a2b216`](https://github.com/reearth/reearth-flow/commit/a2b216)
- Add attribute_manager module and update dependencies ([#33](https://github.com/reearth/reearth-flow/pull/33)) [`8d809c`](https://github.com/reearth/reearth-flow/commit/8d809c)
- Add attributeMerger action implementation ([#29](https://github.com/reearth/reearth-flow/pull/29)) [`61e20e`](https://github.com/reearth/reearth-flow/commit/61e20e)
- Add dependencies and modules, update scope ([#28](https://github.com/reearth/reearth-flow/pull/28)) [`fe317b`](https://github.com/reearth/reearth-flow/commit/fe317b)
- Add eval-expr module and dependencies ([#27](https://github.com/reearth/reearth-flow/pull/27)) [`252644`](https://github.com/reearth/reearth-flow/commit/252644)
- Add offset option to CsvPropertySchema ([#25](https://github.com/reearth/reearth-flow/pull/25)) [`402ac7`](https://github.com/reearth/reearth-flow/commit/402ac7)
- Add HTTP protocol support to URI enum and resolve_operator function ([#24](https://github.com/reearth/reearth-flow/pull/24)) [`bdbf1c`](https://github.com/reearth/reearth-flow/commit/bdbf1c)
- Modify file reader module ([#23](https://github.com/reearth/reearth-flow/pull/23)) [`1e6a1e`](https://github.com/reearth/reearth-flow/commit/1e6a1e)
- Add cli crate ([#19](https://github.com/reearth/reearth-flow/pull/19)) [`54dc6c`](https://github.com/reearth/reearth-flow/commit/54dc6c)
- Add feature_writer module and implement featureWriter action ([#16](https://github.com/reearth/reearth-flow/pull/16)) [`ef3b85`](https://github.com/reearth/reearth-flow/commit/ef3b85)
- Add attributeKeeper action and implement its functionality ([#15](https://github.com/reearth/reearth-flow/pull/15)) [`1ab358`](https://github.com/reearth/reearth-flow/commit/1ab358)
- Modify feature reader module ([#14](https://github.com/reearth/reearth-flow/pull/14)) [`e5ee02`](https://github.com/reearth/reearth-flow/commit/e5ee02)
- Modify dag module ([#13](https://github.com/reearth/reearth-flow/pull/13)) [`c2ddc2`](https://github.com/reearth/reearth-flow/commit/c2ddc2)
- Add action and job modules ([#12](https://github.com/reearth/reearth-flow/pull/12)) [`cae0bf`](https://github.com/reearth/reearth-flow/commit/cae0bf)
- Add execute graph for workflow-runner crate ([#11](https://github.com/reearth/reearth-flow/pull/11)) [`ebab9f`](https://github.com/reearth/reearth-flow/commit/ebab9f)
- Modify list function for storage ([#8](https://github.com/reearth/reearth-flow/pull/8)) [`f3be85`](https://github.com/reearth/reearth-flow/commit/f3be85)
- Add storage crate ([#7](https://github.com/reearth/reearth-flow/pull/7)) [`6eabbe`](https://github.com/reearth/reearth-flow/commit/6eabbe)
- Add workflow-related type definitions ([#5](https://github.com/reearth/reearth-flow/pull/5)) [`5189d7`](https://github.com/reearth/reearth-flow/commit/5189d7)
- Add logging crate ([#3](https://github.com/reearth/reearth-flow/pull/3)) [`6146d0`](https://github.com/reearth/reearth-flow/commit/6146d0)

#### 🔧 Bug Fixes

- Call build_release workflow from release workflow [`086dee`](https://github.com/reearth/reearth-flow/commit/086dee)
- CODEOWNERS syntax for server&#x2F;api directory [`4da1d9`](https://github.com/reearth/reearth-flow/commit/4da1d9)
- Websocket auth error ([#1481](https://github.com/reearth/reearth-flow/pull/1481)) [`f2b96c`](https://github.com/reearth/reearth-flow/commit/f2b96c)
- Add Upload policies to GAR workflow [FLOW-BE-81] ([#1023](https://github.com/reearth/reearth-flow/pull/1023)) [`565ed5`](https://github.com/reearth/reearth-flow/commit/565ed5)
- Update policies workflow [FLOW-BE-52] ([#952](https://github.com/reearth/reearth-flow/pull/952)) [`6e5925`](https://github.com/reearth/reearth-flow/commit/6e5925)
- Ui docker nginx config ([#538](https://github.com/reearth/reearth-flow/pull/538)) [`3cb993`](https://github.com/reearth/reearth-flow/commit/3cb993)

#### 📖 Documentation

- Add release guide for Re:Earth Flow [`4b3062`](https://github.com/reearth/reearth-flow/commit/4b3062)
- Add comprehensive CLAUDE.md documentation for monorepo ([#1245](https://github.com/reearth/reearth-flow/pull/1245)) [`de993d`](https://github.com/reearth/reearth-flow/commit/de993d)

#### ✨ Refactor

- Remove hasReader prop and related logic across components ([#1288](https://github.com/reearth/reearth-flow/pull/1288)) [`6c7bdf`](https://github.com/reearth/reearth-flow/commit/6c7bdf)

#### Miscellaneous Tasks

- Delete CHANGELOG.md [`579a54`](https://github.com/reearth/reearth-flow/commit/579a54)
- Modify CODEOWNERS for &#x2F;server&#x2F;api&#x2F; ownership [`3772b8`](https://github.com/reearth/reearth-flow/commit/3772b8)
- Update CODEOWNERS ([#1600](https://github.com/reearth/reearth-flow/pull/1600)) [`52d932`](https://github.com/reearth/reearth-flow/commit/52d932)
- Delete target&#x2F;rust-analyzer&#x2F;flycheck0 directory [`5e9de7`](https://github.com/reearth/reearth-flow/commit/5e9de7)
- Update CODEOWNERS ([#1195](https://github.com/reearth/reearth-flow/pull/1195)) [`fafbad`](https://github.com/reearth/reearth-flow/commit/fafbad)
- Update labeler.yml ([#1077](https://github.com/reearth/reearth-flow/pull/1077)) [`4b1097`](https://github.com/reearth/reearth-flow/commit/4b1097)
- Add indexmap support in various modules and remove unnecessary print statements ([#1071](https://github.com/reearth/reearth-flow/pull/1071)) [`82bec5`](https://github.com/reearth/reearth-flow/commit/82bec5)
- Update CODEOWNERS [`9d072a`](https://github.com/reearth/reearth-flow/commit/9d072a)
- Add deploy cerbos to the update policy files workflow-2 ([#982](https://github.com/reearth/reearth-flow/pull/982)) [`ba808d`](https://github.com/reearth/reearth-flow/commit/ba808d)
- Add deploy cerbos to the update policy files workflow ([#981](https://github.com/reearth/reearth-flow/pull/981)) [`8e8708`](https://github.com/reearth/reearth-flow/commit/8e8708)
- Fix-add-migration-to-AddUserMember-interactor [FLOW-BE-62] ([#979](https://github.com/reearth/reearth-flow/pull/979)) [`39a67a`](https://github.com/reearth/reearth-flow/commit/39a67a)
- Update CODEOWNERS [`af5074`](https://github.com/reearth/reearth-flow/commit/af5074)
- Add codecov.yml file with coverage and comment configurations ([#399](https://github.com/reearth/reearth-flow/pull/399)) [`392050`](https://github.com/reearth/reearth-flow/commit/392050)
- Update docker dependencies ([#398](https://github.com/reearth/reearth-flow/pull/398)) [`0285af`](https://github.com/reearth/reearth-flow/commit/0285af)
- Rename dockerfile ([#354](https://github.com/reearth/reearth-flow/pull/354)) [`f3ffb6`](https://github.com/reearth/reearth-flow/commit/f3ffb6)
- Update docker dependencies ([#305](https://github.com/reearth/reearth-flow/pull/305)) [`c27b5d`](https://github.com/reearth/reearth-flow/commit/c27b5d)
- Rename crates-ci.yml to ci_worker.yml and update paths in workflows ([#287](https://github.com/reearth/reearth-flow/pull/287)) [`eb7742`](https://github.com/reearth/reearth-flow/commit/eb7742)
- Add .coderabbit.yaml configuration file ([#269](https://github.com/reearth/reearth-flow/pull/269)) [`06a700`](https://github.com/reearth/reearth-flow/commit/06a700)
- Update otel&#x2F;opentelemetry-collector docker tag to v0.101.0 ([#230](https://github.com/reearth/reearth-flow/pull/230)) [`0b4842`](https://github.com/reearth/reearth-flow/commit/0b4842)
- Update cargo dependencies ([#228](https://github.com/reearth/reearth-flow/pull/228)) [`141c33`](https://github.com/reearth/reearth-flow/commit/141c33)
- Remove .vscode config ([#204](https://github.com/reearth/reearth-flow/pull/204)) [`111b82`](https://github.com/reearth/reearth-flow/commit/111b82)
- Update cargo dependencies ([#176](https://github.com/reearth/reearth-flow/pull/176)) [`9be821`](https://github.com/reearth/reearth-flow/commit/9be821)
- Update docker dependencies ([#177](https://github.com/reearth/reearth-flow/pull/177)) [`698c80`](https://github.com/reearth/reearth-flow/commit/698c80)
- Update cargo dependencies ([#128](https://github.com/reearth/reearth-flow/pull/128)) [`3acc84`](https://github.com/reearth/reearth-flow/commit/3acc84)
- Update docker dependencies ([#129](https://github.com/reearth/reearth-flow/pull/129)) [`34015c`](https://github.com/reearth/reearth-flow/commit/34015c)
- Update dependencies and setup logging and tracing ([#118](https://github.com/reearth/reearth-flow/pull/118)) [`3dd3e6`](https://github.com/reearth/reearth-flow/commit/3dd3e6)
- Refactor file path extraction and update dependencies ([#98](https://github.com/reearth/reearth-flow/pull/98)) [`b7ea7b`](https://github.com/reearth/reearth-flow/commit/b7ea7b)
- Add action method to Node struct and implement From trait for NodeType ([#93](https://github.com/reearth/reearth-flow/pull/93)) [`6b0c01`](https://github.com/reearth/reearth-flow/commit/6b0c01)
- Update rust crate clap to 4.5.2 ([#69](https://github.com/reearth/reearth-flow/pull/69)) [`606af6`](https://github.com/reearth/reearth-flow/commit/606af6)
- Add span function to action-log crate ([#84](https://github.com/reearth/reearth-flow/pull/84)) [`3952ec`](https://github.com/reearth/reearth-flow/commit/3952ec)
- Add property_schema macro to convert NodeProperty to PropertySchema ([#72](https://github.com/reearth/reearth-flow/pull/72)) [`c6f469`](https://github.com/reearth/reearth-flow/commit/c6f469)
- Refactor code structure and add missing error module ([#71](https://github.com/reearth/reearth-flow/pull/71)) [`025807`](https://github.com/reearth/reearth-flow/commit/025807)
- Remove dependabot.yml and add renovate.json ([#67](https://github.com/reearth/reearth-flow/pull/67)) [`bd456d`](https://github.com/reearth/reearth-flow/commit/bd456d)
- Update README.md [`755b7a`](https://github.com/reearth/reearth-flow/commit/755b7a)
- Basic setup for flow&#x2F;ui ([#63](https://github.com/reearth/reearth-flow/pull/63)) [`6efd82`](https://github.com/reearth/reearth-flow/commit/6efd82)
- Update dependabot.yml to change package directory to &#x2F;worker ([#65](https://github.com/reearth/reearth-flow/pull/65)) [`ccea3c`](https://github.com/reearth/reearth-flow/commit/ccea3c)
- Modify directory structure ([#64](https://github.com/reearth/reearth-flow/pull/64)) [`b21bbe`](https://github.com/reearth/reearth-flow/commit/b21bbe)
- Rename github actions workflow ([#62](https://github.com/reearth/reearth-flow/pull/62)) [`073d08`](https://github.com/reearth/reearth-flow/commit/073d08)
- Refactor action logging macros ([#61](https://github.com/reearth/reearth-flow/pull/61)) [`c0c5e6`](https://github.com/reearth/reearth-flow/commit/c0c5e6)
- Refactor attribute_keeper to filter out unwanted attributes ([#60](https://github.com/reearth/reearth-flow/pull/60)) [`55707f`](https://github.com/reearth/reearth-flow/commit/55707f)
- Add tracing dependency and update action logging ([#57](https://github.com/reearth/reearth-flow/pull/57)) [`c68e5d`](https://github.com/reearth/reearth-flow/commit/c68e5d)
- Refactor save method to convert ActionDataframe to HashMap ([#53](https://github.com/reearth/reearth-flow/pull/53)) [`b861db`](https://github.com/reearth/reearth-flow/commit/b861db)
- Update dependabot configuration ([#51](https://github.com/reearth/reearth-flow/pull/51)) [`a72728`](https://github.com/reearth/reearth-flow/commit/a72728)
- Add dependabot configuration file ([#44](https://github.com/reearth/reearth-flow/pull/44)) [`270f55`](https://github.com/reearth/reearth-flow/commit/270f55)
- Refactor attribute filtering and renaming logic ([#39](https://github.com/reearth/reearth-flow/pull/39)) [`1cae37`](https://github.com/reearth/reearth-flow/commit/1cae37)
- Refactor join logic in attribute_merger ([#37](https://github.com/reearth/reearth-flow/pull/37)) [`e9d7c3`](https://github.com/reearth/reearth-flow/commit/e9d7c3)
- Modify file_reader module imports ([#35](https://github.com/reearth/reearth-flow/pull/35)) [`aed2cb`](https://github.com/reearth/reearth-flow/commit/aed2cb)
- Refactor attribute filtering and attribute manager ([#34](https://github.com/reearth/reearth-flow/pull/34)) [`d9f8f8`](https://github.com/reearth/reearth-flow/commit/d9f8f8)
- Bump dependencies versions ([#32](https://github.com/reearth/reearth-flow/pull/32)) [`31913b`](https://github.com/reearth/reearth-flow/commit/31913b)
- Refactor expression engine cloning in execution_dag ([#30](https://github.com/reearth/reearth-flow/pull/30)) [`5bd92b`](https://github.com/reearth/reearth-flow/commit/5bd92b)
- Modify logging statements to use debug level ([#26](https://github.com/reearth/reearth-flow/pull/26)) [`90b26e`](https://github.com/reearth/reearth-flow/commit/90b26e)
- Refactor file reader and writer ([#22](https://github.com/reearth/reearth-flow/pull/22)) [`1e89c5`](https://github.com/reearth/reearth-flow/commit/1e89c5)
- Update optimization level in Cargo.toml ([#21](https://github.com/reearth/reearth-flow/pull/21)) [`8bc8ff`](https://github.com/reearth/reearth-flow/commit/8bc8ff)
- Add logging statements to action modules ([#20](https://github.com/reearth/reearth-flow/pull/20)) [`b454c4`](https://github.com/reearth/reearth-flow/commit/b454c4)
- Bump cargo crates ([#10](https://github.com/reearth/reearth-flow/pull/10)) [`6847fb`](https://github.com/reearth/reearth-flow/commit/6847fb)
- Modify crate name for logging crate ([#6](https://github.com/reearth/reearth-flow/pull/6)) [`c2a9df`](https://github.com/reearth/reearth-flow/commit/c2a9df)
- Add cargo deny and cargo update workflow ([#4](https://github.com/reearth/reearth-flow/pull/4)) [`ba0527`](https://github.com/reearth/reearth-flow/commit/ba0527)
- Modify makefile for cargo make ([#2](https://github.com/reearth/reearth-flow/pull/2)) [`f0d0ca`](https://github.com/reearth/reearth-flow/commit/f0d0ca)
- Modify README ([#1](https://github.com/reearth/reearth-flow/pull/1)) [`0f78b1`](https://github.com/reearth/reearth-flow/commit/0f78b1)

#### 

- Remove the reader intermediate data toggle ([#1604](https://github.com/reearth/reearth-flow/pull/1604)) [`22661a`](https://github.com/reearth/reearth-flow/commit/22661a)
- Fix workflow tests ([#1529](https://github.com/reearth/reearth-flow/pull/1529)) [`5b3ff8`](https://github.com/reearth/reearth-flow/commit/5b3ff8)
- Replace user management for the DeleteMe ([#1440](https://github.com/reearth/reearth-flow/pull/1440)) [`2c2122`](https://github.com/reearth/reearth-flow/commit/2c2122)
- Replace user management for the RemoveMyAuth ([#1433](https://github.com/reearth/reearth-flow/pull/1433)) [`d6efa6`](https://github.com/reearth/reearth-flow/commit/d6efa6)
- Add logs for job status unrelible ([#1410](https://github.com/reearth/reearth-flow/pull/1410)) [`a00892`](https://github.com/reearth/reearth-flow/commit/a00892)
- Add logs for job status unrelible ([#1406](https://github.com/reearth/reearth-flow/pull/1406)) [`43fcf4`](https://github.com/reearth/reearth-flow/commit/43fcf4)
- Replace user management for the RemoveMemberFromWorkspace ([#1389](https://github.com/reearth/reearth-flow/pull/1389)) [`3db0cd`](https://github.com/reearth/reearth-flow/commit/3db0cd)
- Replace user management for the UpdateMemberOfWorkspace ([#1387](https://github.com/reearth/reearth-flow/pull/1387)) [`307406`](https://github.com/reearth/reearth-flow/commit/307406)
- Replace user management for the AddMemberToWorkspace ([#1382](https://github.com/reearth/reearth-flow/pull/1382)) [`1315ad`](https://github.com/reearth/reearth-flow/commit/1315ad)
- Replace user management for the DeleteWorkspace ([#1374](https://github.com/reearth/reearth-flow/pull/1374)) [`9c0ca8`](https://github.com/reearth/reearth-flow/commit/9c0ca8)
- Replace user management for the UpdateWorkspace ([#1369](https://github.com/reearth/reearth-flow/pull/1369)) [`3d12a8`](https://github.com/reearth/reearth-flow/commit/3d12a8)
- Replace user management for the CreateWorkspace ([#1366](https://github.com/reearth/reearth-flow/pull/1366)) [`bf6e18`](https://github.com/reearth/reearth-flow/commit/bf6e18)
- Replace user management for the UpdateMe ([#1363](https://github.com/reearth/reearth-flow/pull/1363)) [`30e8e1`](https://github.com/reearth/reearth-flow/commit/30e8e1)
- Replace user management for the SerchUser ([#1357](https://github.com/reearth/reearth-flow/pull/1357)) [`22a604`](https://github.com/reearth/reearth-flow/commit/22a604)
- Replace user management for the GetWorkspaces ([#1350](https://github.com/reearth/reearth-flow/pull/1350)) [`e925d0`](https://github.com/reearth/reearth-flow/commit/e925d0)
- Update config.go ([#1314](https://github.com/reearth/reearth-flow/pull/1314)) [`a890cf`](https://github.com/reearth/reearth-flow/commit/a890cf)
- Delete flow bin file ([#1285](https://github.com/reearth/reearth-flow/pull/1285)) [`0b97df`](https://github.com/reearth/reearth-flow/commit/0b97df)
- Update README.md [`73c14a`](https://github.com/reearth/reearth-flow/commit/73c14a)
- Add claude.md ([#1262](https://github.com/reearth/reearth-flow/pull/1262)) [`fcc3aa`](https://github.com/reearth/reearth-flow/commit/fcc3aa)
- Add workerLogsURL field to Job and related functions ([#1100](https://github.com/reearth/reearth-flow/pull/1100)) [`de0da5`](https://github.com/reearth/reearth-flow/commit/de0da5)
- Remove cleanup call from success case in command.rs ([#1045](https://github.com/reearth/reearth-flow/pull/1045)) [`a7321f`](https://github.com/reearth/reearth-flow/commit/a7321f)
- Add Upload policies to GAR ([#1017](https://github.com/reearth/reearth-flow/pull/1017)) [`feecce`](https://github.com/reearth/reearth-flow/commit/feecce)
- Changes ([#1014](https://github.com/reearth/reearth-flow/pull/1014)) [`289d50`](https://github.com/reearth/reearth-flow/commit/289d50)
- Fix ([#1009](https://github.com/reearth/reearth-flow/pull/1009)) [`4dcba3`](https://github.com/reearth/reearth-flow/commit/4dcba3)
- Hide file upload from project-based deployments ([#969](https://github.com/reearth/reearth-flow/pull/969)) [`b6f023`](https://github.com/reearth/reearth-flow/commit/b6f023)
- Add default role to all action ([#956](https://github.com/reearth/reearth-flow/pull/956)) [`159310`](https://github.com/reearth/reearth-flow/commit/159310)
- Update subscriber configurations to use new environment variables ([#943](https://github.com/reearth/reearth-flow/pull/943)) [`c91682`](https://github.com/reearth/reearth-flow/commit/c91682)
- Fix node deletion ([#892](https://github.com/reearth/reearth-flow/pull/892)) [`fdf9e8`](https://github.com/reearth/reearth-flow/commit/fdf9e8)
- Split loading in to skeleton and splashscreen ([#887](https://github.com/reearth/reearth-flow/pull/887)) [`074088`](https://github.com/reearth/reearth-flow/commit/074088)
- Solely use insert instead of push ([#829](https://github.com/reearth/reearth-flow/pull/829)) [`e87c8b`](https://github.com/reearth/reearth-flow/commit/e87c8b)
- Yaml -&gt; json for engine workflow ([#749](https://github.com/reearth/reearth-flow/pull/749)) [`664f64`](https://github.com/reearth/reearth-flow/commit/664f64)
- Fix selection issue around batching ([#717](https://github.com/reearth/reearth-flow/pull/717)) [`0c0434`](https://github.com/reearth/reearth-flow/commit/0c0434)
- Yaml-&gt;yml ([#712](https://github.com/reearth/reearth-flow/pull/712)) [`a365ce`](https://github.com/reearth/reearth-flow/commit/a365ce)
- Fix batch nodes ([#685](https://github.com/reearth/reearth-flow/pull/685)) [`6aabb2`](https://github.com/reearth/reearth-flow/commit/6aabb2)
- Add lang to user&#x2F;me ([#670](https://github.com/reearth/reearth-flow/pull/670)) [`0c3ea1`](https://github.com/reearth/reearth-flow/commit/0c3ea1)
- &quot;fix(ui): make roomId unique&quot; [`fdc44c`](https://github.com/reearth/reearth-flow/commit/fdc44c)
- Fix ([#613](https://github.com/reearth/reearth-flow/pull/613)) [`de4f38`](https://github.com/reearth/reearth-flow/commit/de4f38)
- Add deployment to project ([#604](https://github.com/reearth/reearth-flow/pull/604)) [`eff2db`](https://github.com/reearth/reearth-flow/commit/eff2db)
- - fix action search ([#579](https://github.com/reearth/reearth-flow/pull/579)) [`87b536`](https://github.com/reearth/reearth-flow/commit/87b536)
- New logo + a little ui tweaks ([#562](https://github.com/reearth/reearth-flow/pull/562)) [`3b31e8`](https://github.com/reearth/reearth-flow/commit/3b31e8)
- - deps upgrade ([#526](https://github.com/reearth/reearth-flow/pull/526)) [`a27e0c`](https://github.com/reearth/reearth-flow/commit/a27e0c)
- Edge reconnect functionality ([#492](https://github.com/reearth/reearth-flow/pull/492)) [`97cdf9`](https://github.com/reearth/reearth-flow/commit/97cdf9)
- Improved shortcuts dialog ui ([#486](https://github.com/reearth/reearth-flow/pull/486)) [`bc007a`](https://github.com/reearth/reearth-flow/commit/bc007a)
- - deps upgrade ([#401](https://github.com/reearth/reearth-flow/pull/401)) [`113ed2`](https://github.com/reearth/reearth-flow/commit/113ed2)
- Allow all ports on localhost. Cleaner and simpler ([#370](https://github.com/reearth/reearth-flow/pull/370)) [`8c16d6`](https://github.com/reearth/reearth-flow/commit/8c16d6)
- Feat[worker]: add new modules and dependencies to worker crate ([#152](https://github.com/reearth/reearth-flow/pull/152)) [`07897d`](https://github.com/reearth/reearth-flow/commit/07897d)
- AttributeDuplicateFilter ([#123](https://github.com/reearth/reearth-flow/pull/123)) [`886bf4`](https://github.com/reearth/reearth-flow/commit/886bf4)
- AttributeStringSearcher ([#121](https://github.com/reearth/reearth-flow/pull/121)) [`133602`](https://github.com/reearth/reearth-flow/commit/133602)
- Feat add reearth-flow-state crate and dependencies ([#50](https://github.com/reearth/reearth-flow/pull/50)) [`edc731`](https://github.com/reearth/reearth-flow/commit/edc731)
- Bump thiserror from 1.0.56 to 1.0.57 ([#45](https://github.com/reearth/reearth-flow/pull/45)) [`775d98`](https://github.com/reearth/reearth-flow/commit/775d98)
- Bump chrono from 0.4.33 to 0.4.34 ([#46](https://github.com/reearth/reearth-flow/pull/46)) [`fb2975`](https://github.com/reearth/reearth-flow/commit/fb2975)

### Dockerfile

#### ✨ Refactor

- Update paths for subscriber build context to reflect new directory structure ([#1079](https://github.com/reearth/reearth-flow/pull/1079)) [`97d1af`](https://github.com/reearth/reearth-flow/commit/97d1af)

### api

#### 🚀 Features

- Add enable to Trigger ([#1635](https://github.com/reearth/reearth-flow/pull/1635)) [`691e8c`](https://github.com/reearth/reearth-flow/commit/691e8c)
- Add variables to Job[FLOW-BE-258] ([#1631](https://github.com/reearth/reearth-flow/pull/1631)) [`90a7f4`](https://github.com/reearth/reearth-flow/commit/90a7f4)
- Add &[#39](https://github.com/reearth/reearth-flow/pull/39);app&[#39](https://github.com/reearth/reearth-flow/pull/39); label to job submission for better tracking [`edfcb6`](https://github.com/reearth/reearth-flow/commit/edfcb6)
- Add variables to Trigger, fix createTrigger and updateTrigger ([#1620](https://github.com/reearth/reearth-flow/pull/1620)) [`7a99b5`](https://github.com/reearth/reearth-flow/commit/7a99b5)
- Add keyword search parameter to deployments, jobs, projects, and triggers queries [FLOW-BE-245] ([#1580](https://github.com/reearth/reearth-flow/pull/1580)) [`f31fd1`](https://github.com/reearth/reearth-flow/commit/f31fd1)
- Get cmsitems isn&[#39](https://github.com/reearth/reearth-flow/pull/39);t working and update latest cms internal api proto ([#1561](https://github.com/reearth/reearth-flow/pull/1561)) [`bf19ed`](https://github.com/reearth/reearth-flow/commit/bf19ed)
- CreateAsset mutation for Large assets[FLOW-BE-212] ([#1551](https://github.com/reearth/reearth-flow/pull/1551)) [`0c48f1`](https://github.com/reearth/reearth-flow/commit/0c48f1)
- Update copyProject mutation to include source parameter ([#1467](https://github.com/reearth/reearth-flow/pull/1467)) [`320090`](https://github.com/reearth/reearth-flow/commit/320090)
- Add project copy and import functionality to GraphQL API  ([#1463](https://github.com/reearth/reearth-flow/pull/1463)) [`0ab45e`](https://github.com/reearth/reearth-flow/commit/0ab45e)
- Enhance UserFacingLog with level, node ID, and node name fields ([#1425](https://github.com/reearth/reearth-flow/pull/1425)) [`b8ae1b`](https://github.com/reearth/reearth-flow/commit/b8ae1b)
- Add user-facing log URLs to jobs and a GraphQL subscription for real-time log updates [FLOW-BE-153] ([#1332](https://github.com/reearth/reearth-flow/pull/1332)) [`36039f`](https://github.com/reearth/reearth-flow/commit/36039f)
- Add Worker_PubSubUserFacingLogTopic to config ([#1304](https://github.com/reearth/reearth-flow/pull/1304)) [`02f573`](https://github.com/reearth/reearth-flow/commit/02f573)
- Add user metadata fields including description, website, photo URL and language ([#1370](https://github.com/reearth/reearth-flow/pull/1370)) [`c9e9dd`](https://github.com/reearth/reearth-flow/commit/c9e9dd)
- Add new worker configuration options for channel buffer size, feature flush threshold, and thread pool size ([#1336](https://github.com/reearth/reearth-flow/pull/1336)) [`6eef0c`](https://github.com/reearth/reearth-flow/commit/6eef0c)
- Enhance CMS asset and model management with pagination and… ([#1322](https://github.com/reearth/reearth-flow/pull/1322)) [`b50a8e`](https://github.com/reearth/reearth-flow/commit/b50a8e)
- Implement CMS data access via gRPC for API server [FLOW-BE-179] ([#1274](https://github.com/reearth/reearth-flow/pull/1274)) [`afcc23`](https://github.com/reearth/reearth-flow/commit/afcc23)
- Update build command to compile from current directory and add main package ([#1303](https://github.com/reearth/reearth-flow/pull/1303)) [`ad9dbc`](https://github.com/reearth/reearth-flow/commit/ad9dbc)
- Add cms schema and related changes ([#1293](https://github.com/reearth/reearth-flow/pull/1293)) [`4a4ff3`](https://github.com/reearth/reearth-flow/commit/4a4ff3)
- Add RUST_LOG and RUST_BACKTRACE environment variables for job submission [`ea39c4`](https://github.com/reearth/reearth-flow/commit/ea39c4)
- Enhance user metadata handling for language support ([#1276](https://github.com/reearth/reearth-flow/pull/1276)) [`13d1b6`](https://github.com/reearth/reearth-flow/commit/13d1b6)
- Extend parameters functionality [FLOW-BE-173] ([#1261](https://github.com/reearth/reearth-flow/pull/1261)) [`ee1b95`](https://github.com/reearth/reearth-flow/commit/ee1b95)
- Gcp scheduler intergration for time-driven triggers [FLOW-BE-156] ([#1215](https://github.com/reearth/reearth-flow/pull/1215)) [`50ebe5`](https://github.com/reearth/reearth-flow/commit/50ebe5)
- Implement project snapshot query and add flush to gcs api[FLOW-BE-117] ([#1111](https://github.com/reearth/reearth-flow/pull/1111)) [`b7aa19`](https://github.com/reearth/reearth-flow/commit/b7aa19)
- Node status resolver and refactor edge execution [FLOW-BE-114] ([#1106](https://github.com/reearth/reearth-flow/pull/1106)) [`48a5fe`](https://github.com/reearth/reearth-flow/commit/48a5fe)
- Fix not to raise an error for GetAuthInfo [FLOW-BE-64] ([#1004](https://github.com/reearth/reearth-flow/pull/1004)) [`5c7ee2`](https://github.com/reearth/reearth-flow/commit/5c7ee2)
- Authorization-and-roles-management-service [FLOW-BE-34] ([#988](https://github.com/reearth/reearth-flow/pull/988)) [`7dacb5`](https://github.com/reearth/reearth-flow/commit/7dacb5)
- Authorization-and-roles-management-service [FLOW-BE-34] ([#872](https://github.com/reearth/reearth-flow/pull/872)) [`d5f585`](https://github.com/reearth/reearth-flow/commit/d5f585)
- Add Logs() ([#780](https://github.com/reearth/reearth-flow/pull/780)) [`4f5079`](https://github.com/reearth/reearth-flow/commit/4f5079)
- Migrate document service from FFI to Thrift ([#939](https://github.com/reearth/reearth-flow/pull/939)) [`a7c106`](https://github.com/reearth/reearth-flow/commit/a7c106)
- Add graphID to Workflow domain [FLOW-BE-10] ([#901](https://github.com/reearth/reearth-flow/pull/901)) [`c80c0c`](https://github.com/reearth/reearth-flow/commit/c80c0c)
- Support env var for batch compute resources ([#908](https://github.com/reearth/reearth-flow/pull/908)) [`af0610`](https://github.com/reearth/reearth-flow/commit/af0610)
- Add compute resources to batch config ([#905](https://github.com/reearth/reearth-flow/pull/905)) [`94285b`](https://github.com/reearth/reearth-flow/commit/94285b)
- SharedURL made accessible through project ([#903](https://github.com/reearth/reearth-flow/pull/903)) [`adb406`](https://github.com/reearth/reearth-flow/commit/adb406)
- Support allowedlocation for batch worker ([#898](https://github.com/reearth/reearth-flow/pull/898)) [`4d443b`](https://github.com/reearth/reearth-flow/commit/4d443b)
- Add resultURLs output, logURL and cancel job functionality with job ([#896](https://github.com/reearth/reearth-flow/pull/896)) [`4dd55e`](https://github.com/reearth/reearth-flow/commit/4dd55e)
- Specify machine type and concurrency info of worker through env vars ([#884](https://github.com/reearth/reearth-flow/pull/884)) [`9c2660`](https://github.com/reearth/reearth-flow/commit/9c2660)
- Authorization-and-roles-management-service ([#580](https://github.com/reearth/reearth-flow/pull/580)) [`2b8af8`](https://github.com/reearth/reearth-flow/commit/2b8af8)
- Url sharing of project ([#850](https://github.com/reearth/reearth-flow/pull/850)) [`8feac1`](https://github.com/reearth/reearth-flow/commit/8feac1)
- Add page-based pagination for deployments ([#804](https://github.com/reearth/reearth-flow/pull/804)) [`0c6db7`](https://github.com/reearth/reearth-flow/commit/0c6db7)
- Support api triggers without results ([#801](https://github.com/reearth/reearth-flow/pull/801)) [`edcbdd`](https://github.com/reearth/reearth-flow/commit/edcbdd)
- Support pagination in triggers ([#794](https://github.com/reearth/reearth-flow/pull/794)) [`4ec2ec`](https://github.com/reearth/reearth-flow/commit/4ec2ec)
- Support description in trigger &amp; update deploymen in trigger ([#790](https://github.com/reearth/reearth-flow/pull/790)) [`12c5bb`](https://github.com/reearth/reearth-flow/commit/12c5bb)
- Support triggers CRUD ([#775](https://github.com/reearth/reearth-flow/pull/775)) [`b68d38`](https://github.com/reearth/reearth-flow/commit/b68d38)
- Support deployments with versioning ([#774](https://github.com/reearth/reearth-flow/pull/774)) [`8d70ab`](https://github.com/reearth/reearth-flow/commit/8d70ab)
- Multi lang support for actions ([#728](https://github.com/reearth/reearth-flow/pull/728)) [`bfe694`](https://github.com/reearth/reearth-flow/commit/bfe694)
- Subscription support for job status ([#724](https://github.com/reearth/reearth-flow/pull/724)) [`ff28af`](https://github.com/reearth/reearth-flow/commit/ff28af)
- Uuid job id and refactors ([#715](https://github.com/reearth/reearth-flow/pull/715)) [`4ed215`](https://github.com/reearth/reearth-flow/commit/4ed215)
- Support project params ([#705](https://github.com/reearth/reearth-flow/pull/705)) [`f29c82`](https://github.com/reearth/reearth-flow/commit/f29c82)
- Run with deployment and job ([#487](https://github.com/reearth/reearth-flow/pull/487)) [`0da810`](https://github.com/reearth/reearth-flow/commit/0da810)
- Add support for actions listing ([#351](https://github.com/reearth/reearth-flow/pull/351)) [`9fd59e`](https://github.com/reearth/reearth-flow/commit/9fd59e)
- Converting workspaces in to single workspace struct ([#310](https://github.com/reearth/reearth-flow/pull/310)) [`ba2495`](https://github.com/reearth/reearth-flow/commit/ba2495)
- Add Workflow to pkg ([#298](https://github.com/reearth/reearth-flow/pull/298)) [`1edb7f`](https://github.com/reearth/reearth-flow/commit/1edb7f)
- Add workflow schema ([#270](https://github.com/reearth/reearth-flow/pull/270)) [`f73789`](https://github.com/reearth/reearth-flow/commit/f73789)
- Initial api server setup ([#192](https://github.com/reearth/reearth-flow/pull/192)) [`979dce`](https://github.com/reearth/reearth-flow/commit/979dce)

#### 🔧 Bug Fixes

- Migrate reearth-flow to use reearth-proto[FLOW-BE-267] ([#1642](https://github.com/reearth/reearth-flow/pull/1642)) [`b22893`](https://github.com/reearth/reearth-flow/commit/b22893)
- Trigger.createdAt is always the current time[FLOW-BE-272] ([#1643](https://github.com/reearth/reearth-flow/pull/1643)) [`ee2f0e`](https://github.com/reearth/reearth-flow/commit/ee2f0e)
- Add alias to CreateWorkspaceInput ([#1638](https://github.com/reearth/reearth-flow/pull/1638)) [`e83a34`](https://github.com/reearth/reearth-flow/commit/e83a34)
- Rename websocket thrift server URL environment variable for consistency ([#1625](https://github.com/reearth/reearth-flow/pull/1625)) [`03e800`](https://github.com/reearth/reearth-flow/commit/03e800)
- Remove workspaces from Getme ([#1588](https://github.com/reearth/reearth-flow/pull/1588)) [`d16710`](https://github.com/reearth/reearth-flow/commit/d16710)
- Add FindByDeployment method to trigger and error handling for active triggers ([#1579](https://github.com/reearth/reearth-flow/pull/1579)) [`969b53`](https://github.com/reearth/reearth-flow/commit/969b53)
- Add createAssetUpload mutation[FLOW-BE-212] ([#1545](https://github.com/reearth/reearth-flow/pull/1545)) [`2f03a9`](https://github.com/reearth/reearth-flow/commit/2f03a9)
- Remove operator check and use permission check by cerbos instead in the CMS interactor ([#1544](https://github.com/reearth/reearth-flow/pull/1544)) [`79572e`](https://github.com/reearth/reearth-flow/commit/79572e)
- Add WORKER_ZSTD_ENABLE val for the compression of the intermediate data ([#1527](https://github.com/reearth/reearth-flow/pull/1527)) [`35de9b`](https://github.com/reearth/reearth-flow/commit/35de9b)
- Update importDocument method to convert data from byte array to int array ([#1486](https://github.com/reearth/reearth-flow/pull/1486)) [`03954c`](https://github.com/reearth/reearth-flow/commit/03954c)
- Update Bytes marshaling and unmarshaling to handle number arrays instead of base64 strings ([#1484](https://github.com/reearth/reearth-flow/pull/1484)) [`436799`](https://github.com/reearth/reearth-flow/commit/436799)
- Update Bytes marshaling and unmarshaling to use number arrays instead of base64 encoding ([#1478](https://github.com/reearth/reearth-flow/pull/1478)) [`0caa86`](https://github.com/reearth/reearth-flow/commit/0caa86)
- Logs and artifacts for jobs aren&[#39](https://github.com/reearth/reearth-flow/pull/39);t getting stored anymore ([#1341](https://github.com/reearth/reearth-flow/pull/1341)) [`ea021a`](https://github.com/reearth/reearth-flow/commit/ea021a)
- Improve job status handling and completion checks in subscr… ([#1339](https://github.com/reearth/reearth-flow/pull/1339)) [`662d93`](https://github.com/reearth/reearth-flow/commit/662d93)
- Enhance job status management and consistency checks ([#1337](https://github.com/reearth/reearth-flow/pull/1337)) [`4b4233`](https://github.com/reearth/reearth-flow/commit/4b4233)
- Remove permission checks in CMS project retrieval ([#1321](https://github.com/reearth/reearth-flow/pull/1321)) [`c3bafa`](https://github.com/reearth/reearth-flow/commit/c3bafa)
- Remove operator checks from asset mutation methods [`01b969`](https://github.com/reearth/reearth-flow/commit/01b969)
- Enforce operator checks in asset mutations ([#1278](https://github.com/reearth/reearth-flow/pull/1278)) [`032d26`](https://github.com/reearth/reearth-flow/commit/032d26)
- Enhance job status handling and monitoring logic[FLOW-BE-171] ([#1271](https://github.com/reearth/reearth-flow/pull/1271)) [`9c16d8`](https://github.com/reearth/reearth-flow/commit/9c16d8)
- Remove token from unique index to fix project unsharing [FLOW-BE-155] ([#1214](https://github.com/reearth/reearth-flow/pull/1214)) [`33704c`](https://github.com/reearth/reearth-flow/commit/33704c)
- Add handling for Cloud Batch status SCHEDULED in conversion ([#1156](https://github.com/reearth/reearth-flow/pull/1156)) [`61270c`](https://github.com/reearth/reearth-flow/commit/61270c)
- Add workspace filter support in trigger [FLOW-BE-26] ([#1133](https://github.com/reearth/reearth-flow/pull/1133)) [`2d5c26`](https://github.com/reearth/reearth-flow/commit/2d5c26)
- Introduce Universal Job Status Monitoring with Self-Cleaning Subscriptions ([#1122](https://github.com/reearth/reearth-flow/pull/1122)) [`00055c`](https://github.com/reearth/reearth-flow/commit/00055c)
- WORKDIR wasn&[#39](https://github.com/reearth/reearth-flow/pull/39);t placed correctly in Dockerfile [`7d2cab`](https://github.com/reearth/reearth-flow/commit/7d2cab)
- Remove proto directory copy from Dockerfile and add heartbeat task[FLOW-BE-107] ([#1101](https://github.com/reearth/reearth-flow/pull/1101)) [`b43f2d`](https://github.com/reearth/reearth-flow/commit/b43f2d)
- Deployment deletion now removes only specified deployment[FLOW-BE-26] [`6557c3`](https://github.com/reearth/reearth-flow/commit/6557c3)
- HandleJobCompletion tasks should happen only after job status has changed to completed ([#1086](https://github.com/reearth/reearth-flow/pull/1086)) [`e980cb`](https://github.com/reearth/reearth-flow/commit/e980cb)
- Update edgeExecution interactor initialization method [`ed32d9`](https://github.com/reearth/reearth-flow/commit/ed32d9)
- Fetch fresh edge status execution data on each iteration [`2993c9`](https://github.com/reearth/reearth-flow/commit/2993c9)
- Add initialization to the edgeExecutionLoader [`5fe8e2`](https://github.com/reearth/reearth-flow/commit/5fe8e2)
- Pass uploaded workflow as URL in submitJob of debug run [FLOW-BE-71] ([#994](https://github.com/reearth/reearth-flow/pull/994)) [`2cf660`](https://github.com/reearth/reearth-flow/commit/2cf660)
- Revert authorization RBAC system ([#985](https://github.com/reearth/reearth-flow/pull/985)) [`79c11f`](https://github.com/reearth/reearth-flow/commit/79c11f)
- Cancelled job should still have log and outputdataURLs is undefined even after job completion ([#919](https://github.com/reearth/reearth-flow/pull/919)) [`64dc41`](https://github.com/reearth/reearth-flow/commit/64dc41)
- Update compute resources through batch config [`d56457`](https://github.com/reearth/reearth-flow/commit/d56457)
- Add cancelled as job status type ([#904](https://github.com/reearth/reearth-flow/pull/904)) [`5266c5`](https://github.com/reearth/reearth-flow/commit/5266c5)
- Fix dependencies among api and subscriber ([#888](https://github.com/reearth/reearth-flow/pull/888)) [`e96aa0`](https://github.com/reearth/reearth-flow/commit/e96aa0)
- Remove permissioncheck on job status [`240da2`](https://github.com/reearth/reearth-flow/commit/240da2)
- Remove permission check from job monitoring ([#803](https://github.com/reearth/reearth-flow/pull/803)) [`bbbe99`](https://github.com/reearth/reearth-flow/commit/bbbe99)
- Move auth middleware from global to protected routes ([#800](https://github.com/reearth/reearth-flow/pull/800)) [`f7a176`](https://github.com/reearth/reearth-flow/commit/f7a176)
- Actions with lang not cached properly ([#730](https://github.com/reearth/reearth-flow/pull/730)) [`7655ad`](https://github.com/reearth/reearth-flow/commit/7655ad)
- Job startedAt should be set [`144ff3`](https://github.com/reearth/reearth-flow/commit/144ff3)
- Reinstate deployment in project schema ([#710](https://github.com/reearth/reearth-flow/pull/710)) [`b36844`](https://github.com/reearth/reearth-flow/commit/b36844)
- Changes in action.json reflection on action test ([#657](https://github.com/reearth/reearth-flow/pull/657)) [`1d3c7b`](https://github.com/reearth/reearth-flow/commit/1d3c7b)
- Api ci&#x2F;cd ([#301](https://github.com/reearth/reearth-flow/pull/301)) [`0091cf`](https://github.com/reearth/reearth-flow/commit/0091cf)

#### 📖 Documentation

- Add GraphQL API documentation for Reearth Flow ([#826](https://github.com/reearth/reearth-flow/pull/826)) [`9cded2`](https://github.com/reearth/reearth-flow/commit/9cded2)

#### ⚡️ Performance

- Optimize WebSocket performance and monitoring intervals [FLOW-BE-162] ([#1234](https://github.com/reearth/reearth-flow/pull/1234)) [`676610`](https://github.com/reearth/reearth-flow/commit/676610)

#### ✨ Refactor

- Asset handling and remove preview type support ([#1275](https://github.com/reearth/reearth-flow/pull/1275)) [`3acc82`](https://github.com/reearth/reearth-flow/commit/3acc82)
- Rename FlushProjectToGcs to SaveSnapshot in GraphQL mutations and resolvers [FLOW-BE-154] ([#1209](https://github.com/reearth/reearth-flow/pull/1209)) [`1a5985`](https://github.com/reearth/reearth-flow/commit/1a5985)
- Update ProjectSnapshot query and related resolver logic to return a single snapshot instead of a list[FLOW-BE-117] ([#1113](https://github.com/reearth/reearth-flow/pull/1113)) [`d5af79`](https://github.com/reearth/reearth-flow/commit/d5af79)
- Move metadata with modularity ([#711](https://github.com/reearth/reearth-flow/pull/711)) [`44fa1c`](https://github.com/reearth/reearth-flow/commit/44fa1c)
- Modify deployments to accept a yaml file, not zip ([#576](https://github.com/reearth/reearth-flow/pull/576)) [`1cc191`](https://github.com/reearth/reearth-flow/commit/1cc191)
- Remove workflow conversion and save workflow to gcs ([#554](https://github.com/reearth/reearth-flow/pull/554)) [`8a3f5d`](https://github.com/reearth/reearth-flow/commit/8a3f5d)
- Run project responsibility ([#500](https://github.com/reearth/reearth-flow/pull/500)) [`a4a4e4`](https://github.com/reearth/reearth-flow/commit/a4a4e4)

#### 🧪 Testing

- Add end-to-end GraphQL tests for document operations[flow-be-75] ([#998](https://github.com/reearth/reearth-flow/pull/998)) [`8d6814`](https://github.com/reearth/reearth-flow/commit/8d6814)

#### Miscellaneous Tasks

- Update dependencies for api[FLOW-BE-214] ([#1482](https://github.com/reearth/reearth-flow/pull/1482)) [`4dd7f4`](https://github.com/reearth/reearth-flow/commit/4dd7f4)
- Remove the code from reearthx&#x2F;account [FLOW-BE-191] ([#1457](https://github.com/reearth/reearth-flow/pull/1457)) [`e587f0`](https://github.com/reearth/reearth-flow/commit/e587f0)
- Refactor Job interactor to Produce Subscriber Independent Status [`ee67b0`](https://github.com/reearth/reearth-flow/commit/ee67b0)
- Add debug statement for submitJob batch [`a9a9dc`](https://github.com/reearth/reearth-flow/commit/a9a9dc)
- Add debug statements on GetJobStatus batch [`f9e7dc`](https://github.com/reearth/reearth-flow/commit/f9e7dc)
- Support extra compute space for the worker batch ([#1013](https://github.com/reearth/reearth-flow/pull/1013)) [`67daa8`](https://github.com/reearth/reearth-flow/commit/67daa8)
- Support feature writer for worker runtime ([#1011](https://github.com/reearth/reearth-flow/pull/1011)) [`9e2025`](https://github.com/reearth/reearth-flow/commit/9e2025)
- Interactor job lint [`f2cf14`](https://github.com/reearth/reearth-flow/commit/f2cf14)
- Debug Run should return job ID [FLOW-BE-16] ([#983](https://github.com/reearth/reearth-flow/pull/983)) [`7a7731`](https://github.com/reearth/reearth-flow/commit/7a7731)
- Fix environment variabile for redis ([#976](https://github.com/reearth/reearth-flow/pull/976)) [`166cbf`](https://github.com/reearth/reearth-flow/commit/166cbf)
- Remove pubsub noop command from batch ([#958](https://github.com/reearth/reearth-flow/pull/958)) [`9dda33`](https://github.com/reearth/reearth-flow/commit/9dda33)
- Save sharing token instead sharing url with project ([#940](https://github.com/reearth/reearth-flow/pull/940)) [`d9fcb0`](https://github.com/reearth/reearth-flow/commit/d9fcb0)
- Refactor job completion method ([#941](https://github.com/reearth/reearth-flow/pull/941)) [`9b6490`](https://github.com/reearth/reearth-flow/commit/9b6490)
- Remove grpc and ffi from dockerfile ([#938](https://github.com/reearth/reearth-flow/pull/938)) [`b7503f`](https://github.com/reearth/reearth-flow/commit/b7503f)
- Add logging for JWT token validation errors ([#916](https://github.com/reearth/reearth-flow/pull/916)) [`b9adef`](https://github.com/reearth/reearth-flow/commit/b9adef)
- Add env vars for worker pubsub topic name [`d2afa6`](https://github.com/reearth/reearth-flow/commit/d2afa6)
- Lint on batch config ([#909](https://github.com/reearth/reearth-flow/pull/909)) [`91a049`](https://github.com/reearth/reearth-flow/commit/91a049)
- Add websocket transport layer to graphql api ([#852](https://github.com/reearth/reearth-flow/pull/852)) [`f65a11`](https://github.com/reearth/reearth-flow/commit/f65a11)
- Rename queries to original name without page suffix ([#825](https://github.com/reearth/reearth-flow/pull/825)) [`cd4393`](https://github.com/reearth/reearth-flow/commit/cd4393)
- Make notificationURL and with optional param for API trigger execution ([#817](https://github.com/reearth/reearth-flow/pull/817)) [`323e1f`](https://github.com/reearth/reearth-flow/commit/323e1f)
- Add support for env vars for flow worker ([#816](https://github.com/reearth/reearth-flow/pull/816)) [`fe5429`](https://github.com/reearth/reearth-flow/commit/fe5429)
- Support output files with special characters in their name [`1b639f`](https://github.com/reearth/reearth-flow/commit/1b639f)
- Add debug log for notification payload [`6b8409`](https://github.com/reearth/reearth-flow/commit/6b8409)
- Refactor monitoring in job and add notification functionality ([#806](https://github.com/reearth/reearth-flow/pull/806)) [`01ad43`](https://github.com/reearth/reearth-flow/commit/01ad43)
- Debug statement for batch related functions ([#802](https://github.com/reearth/reearth-flow/pull/802)) [`1d1331`](https://github.com/reearth/reearth-flow/commit/1d1331)
- Make description required for triggers ([#795](https://github.com/reearth/reearth-flow/pull/795)) [`7fe96e`](https://github.com/reearth/reearth-flow/commit/7fe96e)
- Add trigger e2e test ([#778](https://github.com/reearth/reearth-flow/pull/778)) [`b307fd`](https://github.com/reearth/reearth-flow/commit/b307fd)
- Return projectID with deployment in resolver ([#762](https://github.com/reearth/reearth-flow/pull/762)) [`93a400`](https://github.com/reearth/reearth-flow/commit/93a400)
- Make projectID optional for deployments ([#757](https://github.com/reearth/reearth-flow/pull/757)) [`776e35`](https://github.com/reearth/reearth-flow/commit/776e35)
- Support HEAD method for served File and metadata endpoint ([#719](https://github.com/reearth/reearth-flow/pull/719)) [`7d640a`](https://github.com/reearth/reearth-flow/commit/7d640a)
- Fix always-false condition and format code ([#464](https://github.com/reearth/reearth-flow/pull/464)) [`711fe9`](https://github.com/reearth/reearth-flow/commit/711fe9)
- Add gcs env example and refactor config ([#278](https://github.com/reearth/reearth-flow/pull/278)) [`3008d6`](https://github.com/reearth/reearth-flow/commit/3008d6)
- Fix env example ([#206](https://github.com/reearth/reearth-flow/pull/206)) [`61e356`](https://github.com/reearth/reearth-flow/commit/61e356)

### api, engine

#### 🔧 Bug Fixes

- Add node status tracking with configurable propagation delay ([#1114](https://github.com/reearth/reearth-flow/pull/1114)) [`9e78e3`](https://github.com/reearth/reearth-flow/commit/9e78e3)

#### Miscellaneous Tasks

- Add tracing instrumentation to XML namespace handling ([#1584](https://github.com/reearth/reearth-flow/pull/1584)) [`fd6f2c`](https://github.com/reearth/reearth-flow/commit/fd6f2c)

### api, engine, subscriber

#### Miscellaneous Tasks

- Debug node staus event propogation [`d289b6`](https://github.com/reearth/reearth-flow/commit/d289b6)

### api, subscriber

#### 🚀 Features

- Implement job completion event handling with Redis integration ([#1603](https://github.com/reearth/reearth-flow/pull/1603)) [`3b001f`](https://github.com/reearth/reearth-flow/commit/3b001f)
- Edge statuses with intermediate data [FLOW-BE-24] ([#1057](https://github.com/reearth/reearth-flow/pull/1057)) [`6381d9`](https://github.com/reearth/reearth-flow/commit/6381d9)

#### 🔧 Bug Fixes

- Normalize log level to uppercase and change displayMessage to message ([#1512](https://github.com/reearth/reearth-flow/pull/1512)) [`17ceaa`](https://github.com/reearth/reearth-flow/commit/17ceaa)
- Intermediate data url is not correct and refactor ([#1081](https://github.com/reearth/reearth-flow/pull/1081)) [`06229d`](https://github.com/reearth/reearth-flow/commit/06229d)
- Disentangle edgeExecution from jobs ([#1076](https://github.com/reearth/reearth-flow/pull/1076)) [`c5abc9`](https://github.com/reearth/reearth-flow/commit/c5abc9)

#### Miscellaneous Tasks

- Refactor and change types to be more appropriate ([#1115](https://github.com/reearth/reearth-flow/pull/1115)) [`27f0ea`](https://github.com/reearth/reearth-flow/commit/27f0ea)
- Remove edgeExecution and refactor NE id on subscriber ([#1109](https://github.com/reearth/reearth-flow/pull/1109)) [`8b7e9b`](https://github.com/reearth/reearth-flow/commit/8b7e9b)
- Debug edge status update ([#1067](https://github.com/reearth/reearth-flow/pull/1067)) [`aa901e`](https://github.com/reearth/reearth-flow/commit/aa901e)

### api, ui


### api&#x2F;engine

#### ✨ Refactor

- Change env val for intermediate data compress ([#1535](https://github.com/reearth/reearth-flow/pull/1535)) [`c66829`](https://github.com/reearth/reearth-flow/commit/c66829)

### api&#x2F;websocket

#### 🚀 Features

- Add createHistorySnapshot and websocket snapshot handling [FLOW-BE-143] ([#1194](https://github.com/reearth/reearth-flow/pull/1194)) [`ee8288`](https://github.com/reearth/reearth-flow/commit/ee8288)

### attribute

#### 🔧 Bug Fixes

- Reorder enum variants for consistent serialization ([#1632](https://github.com/reearth/reearth-flow/pull/1632)) [`c3910b`](https://github.com/reearth/reearth-flow/commit/c3910b)

### broadcast

#### ✨ Refactor

- Remove unused variable in BroadcastGroup sync logic ([#1429](https://github.com/reearth/reearth-flow/pull/1429)) [`77615b`](https://github.com/reearth/reearth-flow/commit/77615b)

### ci

#### 🚀 Features

- Add conditional check for version comparison in CI workflow ([#866](https://github.com/reearth/reearth-flow/pull/866)) [`c98148`](https://github.com/reearth/reearth-flow/commit/c98148)

#### 🔧 Bug Fixes

- Specify Dockerfile path in build_deploy_subscriber.yml ([#1078](https://github.com/reearth/reearth-flow/pull/1078)) [`f07857`](https://github.com/reearth/reearth-flow/commit/f07857)

#### ✨ Refactor

- Remove Rust installation steps and clean up CI workflow for Go ([#1610](https://github.com/reearth/reearth-flow/pull/1610)) ([#1616](https://github.com/reearth/reearth-flow/pull/1616)) [`9a4374`](https://github.com/reearth/reearth-flow/commit/9a4374)

#### Miscellaneous Tasks

- Update websocket deployment path ([#911](https://github.com/reearth/reearth-flow/pull/911)) [`b40cd9`](https://github.com/reearth/reearth-flow/commit/b40cd9)
- Update Docker build context and Dockerfile path for API deployment ([#907](https://github.com/reearth/reearth-flow/pull/907)) [`b3d065`](https://github.com/reearth/reearth-flow/commit/b3d065)
- Remove GCS storage feature flag from build configuration ([#906](https://github.com/reearth/reearth-flow/pull/906)) [`ecc8c1`](https://github.com/reearth/reearth-flow/commit/ecc8c1)
- Update websocket labeler path and improve bug report template ([#869](https://github.com/reearth/reearth-flow/pull/869)) [`b67a96`](https://github.com/reearth/reearth-flow/commit/b67a96)
- Add support for lock files in code rabbit configuration ([#299](https://github.com/reearth/reearth-flow/pull/299)) [`31c62f`](https://github.com/reearth/reearth-flow/commit/31c62f)

### cicd

#### Miscellaneous Tasks

- Update labeler.yml to include worker and cicd directories ([#181](https://github.com/reearth/reearth-flow/pull/181)) [`670203`](https://github.com/reearth/reearth-flow/commit/670203)

### citygml

#### 🔧 Bug Fixes

- Citygml multi-curve and composite-curve parsing fixed. ([#1690](https://github.com/reearth/reearth-flow/pull/1690)) [`fece81`](https://github.com/reearth/reearth-flow/commit/fece81)

### cli

#### 🚀 Features

- Update CLI and worker command to include version information ([#864](https://github.com/reearth/reearth-flow/pull/864)) [`2353b0`](https://github.com/reearth/reearth-flow/commit/2353b0)

### dem

#### 🚀 Features

- Plateau4 quality-check workflow and related changes ([#1637](https://github.com/reearth/reearth-flow/pull/1637)) [`6fdc47`](https://github.com/reearth/reearth-flow/commit/6fdc47)

### deps

#### Miscellaneous Tasks

- Bump express in &#x2F;worker&#x2F;tools&#x2F;plateau-gis-quality-checker ([#494](https://github.com/reearth/reearth-flow/pull/494)) [`a7f3d4`](https://github.com/reearth/reearth-flow/commit/a7f3d4)
- Bump quinn-proto from 0.11.6 to 0.11.8 in &#x2F;worker ([#466](https://github.com/reearth/reearth-flow/pull/466)) [`db5808`](https://github.com/reearth/reearth-flow/commit/db5808)
- Bump object_store from 0.10.1 to 0.10.2 in &#x2F;worker ([#366](https://github.com/reearth/reearth-flow/pull/366)) [`21824e`](https://github.com/reearth/reearth-flow/commit/21824e)
- Bump openssl from 0.10.64 to 0.10.66 in &#x2F;worker ([#359](https://github.com/reearth/reearth-flow/pull/359)) [`34131e`](https://github.com/reearth/reearth-flow/commit/34131e)
- Bump tj-actions&#x2F;changed-files in &#x2F;.github&#x2F;workflows ([#180](https://github.com/reearth/reearth-flow/pull/180)) [`63aecb`](https://github.com/reearth/reearth-flow/commit/63aecb)
- Bump rustls from 0.21.10 to 0.21.11 in &#x2F;worker ([#160](https://github.com/reearth/reearth-flow/pull/160)) [`250d22`](https://github.com/reearth/reearth-flow/commit/250d22)
- Bump h2 from 0.3.24 to 0.3.26 in &#x2F;worker ([#136](https://github.com/reearth/reearth-flow/pull/136)) [`4f963b`](https://github.com/reearth/reearth-flow/commit/4f963b)
- Bump mio from 0.8.10 to 0.8.11 in &#x2F;worker ([#82](https://github.com/reearth/reearth-flow/pull/82)) [`4f45ea`](https://github.com/reearth/reearth-flow/commit/4f45ea)
- Bump serde_json from 1.0.113 to 1.0.114 ([#58](https://github.com/reearth/reearth-flow/pull/58)) [`c8cd70`](https://github.com/reearth/reearth-flow/commit/c8cd70)
- Bump serde from 1.0.196 to 1.0.197 ([#59](https://github.com/reearth/reearth-flow/pull/59)) [`7e25b0`](https://github.com/reearth/reearth-flow/commit/7e25b0)
- Bump serde_yaml from 0.9.31 to 0.9.32 ([#54](https://github.com/reearth/reearth-flow/pull/54)) [`5bfa20`](https://github.com/reearth/reearth-flow/commit/5bfa20)
- Bump anyhow from 1.0.79 to 1.0.80 ([#55](https://github.com/reearth/reearth-flow/pull/55)) [`4dc8c0`](https://github.com/reearth/reearth-flow/commit/4dc8c0)
- Bump clap from 4.5.0 to 4.5.1 ([#52](https://github.com/reearth/reearth-flow/pull/52)) [`6ad7b8`](https://github.com/reearth/reearth-flow/commit/6ad7b8)
- Weekly &#x60;cargo update&#x60; ([#31](https://github.com/reearth/reearth-flow/pull/31)) [`3c9ded`](https://github.com/reearth/reearth-flow/commit/3c9ded)
- Weekly cargo update ([#18](https://github.com/reearth/reearth-flow/pull/18)) [`07471d`](https://github.com/reearth/reearth-flow/commit/07471d)
- Weekly &#x60;cargo update&#x60; ([#9](https://github.com/reearth/reearth-flow/pull/9)) [`ca5bb4`](https://github.com/reearth/reearth-flow/commit/ca5bb4)

### docs

#### ✨ Refactor

- Enhance JSON schema documentation for various processors and parameters ([#1324](https://github.com/reearth/reearth-flow/pull/1324)) [`7c50b3`](https://github.com/reearth/reearth-flow/commit/7c50b3)
- Update descriptions and parameter documentation for processors and sources ([#1323](https://github.com/reearth/reearth-flow/pull/1323)) [`b10099`](https://github.com/reearth/reearth-flow/commit/b10099)

### engine

#### 🚀 Features

- Add plateau-tiles-test to test workflow MVT and Cesium 3D Tiles output ([#1689](https://github.com/reearth/reearth-flow/pull/1689)) [`aa0093`](https://github.com/reearth/reearth-flow/commit/aa0093)
- Frn veg workflow added ([#1688](https://github.com/reearth/reearth-flow/pull/1688)) [`51bffe`](https://github.com/reearth/reearth-flow/commit/51bffe)
- Implement DmGeometricAttributes ([#1686](https://github.com/reearth/reearth-flow/pull/1686)) [`80b498`](https://github.com/reearth/reearth-flow/commit/80b498)
- Build ancestors attributes for nested objects ([#1668](https://github.com/reearth/reearth-flow/pull/1668)) [`18cca2`](https://github.com/reearth/reearth-flow/commit/18cca2)
- Quality-check lsld workflow ([#1679](https://github.com/reearth/reearth-flow/pull/1679)) [`f35cce`](https://github.com/reearth/reearth-flow/commit/f35cce)
- 09-brid-tun-ubld workflow added ([#1675](https://github.com/reearth/reearth-flow/pull/1675)) [`2128b4`](https://github.com/reearth/reearth-flow/commit/2128b4)
- Output correct MVT tags for data-convert transportation workflow ([#1628](https://github.com/reearth/reearth-flow/pull/1628)) [`a05ed8`](https://github.com/reearth/reearth-flow/commit/a05ed8)
- Add spatial filter module and integrate into action factory mappings ([#1665](https://github.com/reearth/reearth-flow/pull/1665)) [`97b78e`](https://github.com/reearth/reearth-flow/commit/97b78e)
- Add support for Point geometry in 2D and 3D buffering ([#1661](https://github.com/reearth/reearth-flow/pull/1661)) [`c106c1`](https://github.com/reearth/reearth-flow/commit/c106c1)
- Improve GLTF material handling ([#1653](https://github.com/reearth/reearth-flow/pull/1653)) [`de48bb`](https://github.com/reearth/reearth-flow/commit/de48bb)
- Add quality-check workflow for flood hazard area ([#1639](https://github.com/reearth/reearth-flow/pull/1639)) [`8db057`](https://github.com/reearth/reearth-flow/commit/8db057)
- Add HorizontalReprojector for geometry transformations ([#1636](https://github.com/reearth/reearth-flow/pull/1636)) [`0e2b9f`](https://github.com/reearth/reearth-flow/commit/0e2b9f)
- Support geometry processing in CsvWriter ([#1619](https://github.com/reearth/reearth-flow/pull/1619)) [`64e2db`](https://github.com/reearth/reearth-flow/commit/64e2db)
- Support non ascii encoding in shapefile reader ([#1624](https://github.com/reearth/reearth-flow/pull/1624)) [`60d040`](https://github.com/reearth/reearth-flow/commit/60d040)
- Support geometry processing in CsvReader ([#1615](https://github.com/reearth/reearth-flow/pull/1615)) [`5cf119`](https://github.com/reearth/reearth-flow/commit/5cf119)
- Gltfwriter flowgeometry3d support ([#1609](https://github.com/reearth/reearth-flow/pull/1609)) [`7f6cdd`](https://github.com/reearth/reearth-flow/commit/7f6cdd)
- ThreeDimensionForcer action ([#1607](https://github.com/reearth/reearth-flow/pull/1607)) [`582d87`](https://github.com/reearth/reearth-flow/commit/582d87)
- Quality-check luse urf area workflow ([#1605](https://github.com/reearth/reearth-flow/pull/1605)) [`7198a3`](https://github.com/reearth/reearth-flow/commit/7198a3)
- Add Specialized Constants &amp; Utilities to expression system ([#1542](https://github.com/reearth/reearth-flow/pull/1542)) [`364c59`](https://github.com/reearth/reearth-flow/commit/364c59)
- Quality-check transportation workflow ([#1596](https://github.com/reearth/reearth-flow/pull/1596)) [`e605c3`](https://github.com/reearth/reearth-flow/commit/e605c3)
- Add hyperbolic functions to expression system ([#1541](https://github.com/reearth/reearth-flow/pull/1541)) [`486e22`](https://github.com/reearth/reearth-flow/commit/486e22)
- Add trigonometric functions to expression system ([#1539](https://github.com/reearth/reearth-flow/pull/1539)) [`0ce534`](https://github.com/reearth/reearth-flow/commit/0ce534)
- Enhance data conversion workflow 01-bldg with additional nodes and logic ([#1560](https://github.com/reearth/reearth-flow/pull/1560)) [`317d74`](https://github.com/reearth/reearth-flow/commit/317d74)
- Improve XPath query for finding nodes in BuildingUsageAttributeValidator ([#1585](https://github.com/reearth/reearth-flow/pull/1585)) [`af3bab`](https://github.com/reearth/reearth-flow/commit/af3bab)
- Add support for converting polygons to geometry in shapefileReader [`7b16cf`](https://github.com/reearth/reearth-flow/commit/7b16cf)
- ObjReader should support external material as a  parameter ([#1562](https://github.com/reearth/reearth-flow/pull/1562)) [`59348b`](https://github.com/reearth/reearth-flow/commit/59348b)
- Add qc_result_ok file generation for building quality check ([#1554](https://github.com/reearth/reearth-flow/pull/1554)) [`3562af`](https://github.com/reearth/reearth-flow/commit/3562af)
- Add error counting for solid intersection quality check ([#1553](https://github.com/reearth/reearth-flow/pull/1553)) [`87d485`](https://github.com/reearth/reearth-flow/commit/87d485)
- Csg and solid intersection workflow ([#1552](https://github.com/reearth/reearth-flow/pull/1552)) [`cfef22`](https://github.com/reearth/reearth-flow/commit/cfef22)
- Generate qc_result_ok file when all quality checks have passed ([#1550](https://github.com/reearth/reearth-flow/pull/1550)) [`b9f0bf`](https://github.com/reearth/reearth-flow/commit/b9f0bf)
- Bundle output files into a ZIP archive ([#1530](https://github.com/reearth/reearth-flow/pull/1530)) [`09e70e`](https://github.com/reearth/reearth-flow/commit/09e70e)
- Add summarize error counts feature ([#1526](https://github.com/reearth/reearth-flow/pull/1526)) [`7e0fc1`](https://github.com/reearth/reearth-flow/commit/7e0fc1)
- Add zstd compression to jsonl intermediate data ([#1522](https://github.com/reearth/reearth-flow/pull/1522)) [`816fb4`](https://github.com/reearth/reearth-flow/commit/816fb4)
- Enhance polygon parsing to support multiple outer rings and holes for geopackageReader ([#1503](https://github.com/reearth/reearth-flow/pull/1503)) [`461ead`](https://github.com/reearth/reearth-flow/commit/461ead)
- Add GltfReader for reading 3D models from glTF 2.0 files and update schema files ([#1516](https://github.com/reearth/reearth-flow/pull/1516)) [`0cf4d0`](https://github.com/reearth/reearth-flow/commit/0cf4d0)
- Add ObjWriter and update mappings for OBJ file support ([#1517](https://github.com/reearth/reearth-flow/pull/1517)) [`6c28c4`](https://github.com/reearth/reearth-flow/commit/6c28c4)
- Add support for optional script and pythonfile parameters in PythonScriptProcessor ([#1505](https://github.com/reearth/reearth-flow/pull/1505)) [`ed1c44`](https://github.com/reearth/reearth-flow/commit/ed1c44)
- Add PLATEAU4.BuildingPartConnectivityChecker ([#1495](https://github.com/reearth/reearth-flow/pull/1495)) [`46e26a`](https://github.com/reearth/reearth-flow/commit/46e26a)
- Add validation to detect BuildingPart containing LOD0&#x2F;LOD1 geometry ([#1494](https://github.com/reearth/reearth-flow/pull/1494)) [`1c0b18`](https://github.com/reearth/reearth-flow/commit/1c0b18)
- Add PLATEAU4.DestinationMeshCodeExtractor and mesh code validation ([#1485](https://github.com/reearth/reearth-flow/pull/1485)) [`d82e3f`](https://github.com/reearth/reearth-flow/commit/d82e3f)
- Plateau4 qc 02 solid boundary validator ([#1475](https://github.com/reearth/reearth-flow/pull/1475)) [`1ba588`](https://github.com/reearth/reearth-flow/commit/1ba588)
- Add surface intersection check for LOD0 surfaces ([#1464](https://github.com/reearth/reearth-flow/pull/1464)) [`e86d7b`](https://github.com/reearth/reearth-flow/commit/e86d7b)
- Enhance OBJ reader to support material properties ([#1435](https://github.com/reearth/reearth-flow/pull/1435)) [`d1c381`](https://github.com/reearth/reearth-flow/commit/d1c381)
- Add SurfaceValidator3D sub-workflow ([#1430](https://github.com/reearth/reearth-flow/pull/1430)) [`e80065`](https://github.com/reearth/reearth-flow/commit/e80065)
- Add GeoPackage fileReader support ([#1419](https://github.com/reearth/reearth-flow/pull/1419)) [`0d4c41`](https://github.com/reearth/reearth-flow/commit/0d4c41)
- Workflow unit testing ([#1417](https://github.com/reearth/reearth-flow/pull/1417)) [`d281db`](https://github.com/reearth/reearth-flow/commit/d281db)
- Add ObjReader for importing 3D models from Wavefront OBJ files ([#1409](https://github.com/reearth/reearth-flow/pull/1409)) [`6d1965`](https://github.com/reearth/reearth-flow/commit/6d1965)
- Add support for python processor as action ([#1397](https://github.com/reearth/reearth-flow/pull/1397)) [`29e575`](https://github.com/reearth/reearth-flow/commit/29e575)
- Implement 2D surface validation submodule for PLATEAU4 building quality check ([#1399](https://github.com/reearth/reearth-flow/pull/1399)) [`aa3e35`](https://github.com/reearth/reearth-flow/commit/aa3e35)
- Enhance CzmlReader to support additional geometries including ellipses and rectangles ([#1377](https://github.com/reearth/reearth-flow/pull/1377)) [`7d5f65`](https://github.com/reearth/reearth-flow/commit/7d5f65)
- Add CzmlReader for reading CZML files and update related components ([#1362](https://github.com/reearth/reearth-flow/pull/1362)) [`7c815f`](https://github.com/reearth/reearth-flow/commit/7c815f)
- Gltf compression ([#1351](https://github.com/reearth/reearth-flow/pull/1351)) [`8add85`](https://github.com/reearth/reearth-flow/commit/8add85)
- Add CityGML geometry support, fix decimal precision for Clipper action ([#1345](https://github.com/reearth/reearth-flow/pull/1345)) [`61c10d`](https://github.com/reearth/reearth-flow/commit/61c10d)
- Add shapefile support with reader implementation ([#1340](https://github.com/reearth/reearth-flow/pull/1340)) [`e5819c`](https://github.com/reearth/reearth-flow/commit/e5819c)
- Add missing actions and update descriptions in localization files for better (though partial) i18n support ([#1342](https://github.com/reearth/reearth-flow/pull/1342)) [`0a3da6`](https://github.com/reearth/reearth-flow/commit/0a3da6)
- Add titles to parameters in action documentation for clarity ([#1335](https://github.com/reearth/reearth-flow/pull/1335)) [`bb5bea`](https://github.com/reearth/reearth-flow/commit/bb5bea)
- Enhance parameter documentation and update package versions ([#1329](https://github.com/reearth/reearth-flow/pull/1329)) [`1f940b`](https://github.com/reearth/reearth-flow/commit/1f940b)
- Quality-check workflow for bldg (WIP) ([#1299](https://github.com/reearth/reearth-flow/pull/1299)) [`8c7192`](https://github.com/reearth/reearth-flow/commit/8c7192)
- Enhance WasmRuntimeExecutor to support downloading source code from URLs ([#1297](https://github.com/reearth/reearth-flow/pull/1297)) [`084d3a`](https://github.com/reearth/reearth-flow/commit/084d3a)
- Add common quality-check workflow ([#1291](https://github.com/reearth/reearth-flow/pull/1291)) [`9da18e`](https://github.com/reearth/reearth-flow/commit/9da18e)
- Add HTTPS schema support for XML validator processor ([#1265](https://github.com/reearth/reearth-flow/pull/1265)) [`cee3c5`](https://github.com/reearth/reearth-flow/commit/cee3c5)
- Add stdout log event publishing ([#1167](https://github.com/reearth/reearth-flow/pull/1167)) [`0c7401`](https://github.com/reearth/reearth-flow/commit/0c7401)
- Introduce DynamicFileWriter to support both console and file logging layers [FLOW-BE-94] ([#1097](https://github.com/reearth/reearth-flow/pull/1097)) [`b3e8a8`](https://github.com/reearth/reearth-flow/commit/b3e8a8)
- Set logger level of action-log to Trace instead of Info ([#1132](https://github.com/reearth/reearth-flow/pull/1132)) [`d24b5d`](https://github.com/reearth/reearth-flow/commit/d24b5d)
- Implemented ThreeDimensionPlanarityRotator ([#1084](https://github.com/reearth/reearth-flow/pull/1084)) [`85cee5`](https://github.com/reearth/reearth-flow/commit/85cee5)
- Implemented JPStandardGridAccumulator ([#1047](https://github.com/reearth/reearth-flow/pull/1047)) [`8c2529`](https://github.com/reearth/reearth-flow/commit/8c2529)
- Add NoteStatusEvent support ([#1103](https://github.com/reearth/reearth-flow/pull/1103)) [`0c1208`](https://github.com/reearth/reearth-flow/commit/0c1208)
- Update version to 0.0.43 and add BoundsExtractor action with default values ([#1040](https://github.com/reearth/reearth-flow/pull/1040)) [`6e2733`](https://github.com/reearth/reearth-flow/commit/6e2733)
- Add default values for AttributeValue and update workflow schemas ([#1034](https://github.com/reearth/reearth-flow/pull/1034)) [`56a188`](https://github.com/reearth/reearth-flow/commit/56a188)
- Implemented SurfaceFootprintReplacer ([#997](https://github.com/reearth/reearth-flow/pull/997)) [`d5b1ec`](https://github.com/reearth/reearth-flow/commit/d5b1ec)
- Add &[#39](https://github.com/reearth/reearth-flow/pull/39);schema&[#39](https://github.com/reearth/reearth-flow/pull/39); input port to actions and update dependencies ([#1027](https://github.com/reearth/reearth-flow/pull/1027)) [`b0ec56`](https://github.com/reearth/reearth-flow/commit/b0ec56)
- Add new quality check workflow for PLATEAU4 and update paths in existing configurations ([#1001](https://github.com/reearth/reearth-flow/pull/1001)) [`95846e`](https://github.com/reearth/reearth-flow/commit/95846e)
- Add ZipFileWriter sink and update related documentation ([#986](https://github.com/reearth/reearth-flow/pull/986)) [`f4af13`](https://github.com/reearth/reearth-flow/commit/f4af13)
- Implemented LineOnLineOverlayer ([#947](https://github.com/reearth/reearth-flow/pull/947)) [`3a2ef5`](https://github.com/reearth/reearth-flow/commit/3a2ef5)
- Enhance I18nSchema with parameter support and update related JSON schemas ([#964](https://github.com/reearth/reearth-flow/pull/964)) [`9257a8`](https://github.com/reearth/reearth-flow/commit/9257a8)
- Add json_merge_patch to json module ([#960](https://github.com/reearth/reearth-flow/pull/960)) [`bbfe68`](https://github.com/reearth/reearth-flow/commit/bbfe68)
- Update version numbers and add AttributeConversionTable processor ([#954](https://github.com/reearth/reearth-flow/pull/954)) [`ea8a3b`](https://github.com/reearth/reearth-flow/commit/ea8a3b)
- Add workflow example for PLATEAU4-A009-4 ([#931](https://github.com/reearth/reearth-flow/pull/931)) [`f8e675`](https://github.com/reearth/reearth-flow/commit/f8e675)
- Add rhai support and update action schemas ([#930](https://github.com/reearth/reearth-flow/pull/930)) [`6add56`](https://github.com/reearth/reearth-flow/commit/6add56)
- Add SQL support with new SqlReader and related error handling ([#927](https://github.com/reearth/reearth-flow/pull/927)) [`e826bd`](https://github.com/reearth/reearth-flow/commit/e826bd)
- Add SQL adapter with error handling and database kind support ([#921](https://github.com/reearth/reearth-flow/pull/921)) [`e8d739`](https://github.com/reearth/reearth-flow/commit/e8d739)
- Add XML writer functionality and update dependencies ([#897](https://github.com/reearth/reearth-flow/pull/897)) [`84f003`](https://github.com/reearth/reearth-flow/commit/84f003)
- Add ShapefileWriter sink and related files ([#895](https://github.com/reearth/reearth-flow/pull/895)) [`e5bb18`](https://github.com/reearth/reearth-flow/commit/e5bb18)
- Update thread management and add num_cpus dependency ([#885](https://github.com/reearth/reearth-flow/pull/885)) [`6fe06e`](https://github.com/reearth/reearth-flow/commit/6fe06e)
- Add json-subscriber dependency and update logging configuration ([#883](https://github.com/reearth/reearth-flow/pull/883)) [`09d0a8`](https://github.com/reearth/reearth-flow/commit/09d0a8)
- Add rayon dependency and increase thread count ([#881](https://github.com/reearth/reearth-flow/pull/881)) [`14b23a`](https://github.com/reearth/reearth-flow/commit/14b23a)
- Add CzmlWriter sink and related documentation ([#874](https://github.com/reearth/reearth-flow/pull/874)) [`0a545c`](https://github.com/reearth/reearth-flow/commit/0a545c)
- Update plateau-gis-converter dependency to v0.7.6 and add new workflow example ([#873](https://github.com/reearth/reearth-flow/pull/873)) [`b93975`](https://github.com/reearth/reearth-flow/commit/b93975)
- Add datetime module and enhance datetime parsing functionality ([#870](https://github.com/reearth/reearth-flow/pull/870)) [`bfe471`](https://github.com/reearth/reearth-flow/commit/bfe471)
- Update versioning in Cargo.toml files and add version check in CI workflow ([#865](https://github.com/reearth/reearth-flow/pull/865)) [`9d6170`](https://github.com/reearth/reearth-flow/commit/9d6170)
- Add CMS workflow generation and quality check scripts ([#861](https://github.com/reearth/reearth-flow/pull/861)) [`d53760`](https://github.com/reearth/reearth-flow/commit/d53760)
- Add PLATEAU4-A009-10 workflow example and usage documentation ([#859](https://github.com/reearth/reearth-flow/pull/859)) [`798e25`](https://github.com/reearth/reearth-flow/commit/798e25)
- Implemented AreaOnAreaOverlayer ([#858](https://github.com/reearth/reearth-flow/pull/858)) [`1d38ff`](https://github.com/reearth/reearth-flow/commit/1d38ff)
- Add compressOutput property to action schema and update workflows ([#857](https://github.com/reearth/reearth-flow/pull/857)) [`c1df7b`](https://github.com/reearth/reearth-flow/commit/c1df7b)
- Implemented Unifier ([#851](https://github.com/reearth/reearth-flow/pull/851)) [`afdce4`](https://github.com/reearth/reearth-flow/commit/afdce4)
- Update workflow examples with specific naming and output paths ([#853](https://github.com/reearth/reearth-flow/pull/853)) [`1645cf`](https://github.com/reearth/reearth-flow/commit/1645cf)
- Improved Dissolver ([#840](https://github.com/reearth/reearth-flow/pull/840)) [`297d37`](https://github.com/reearth/reearth-flow/commit/297d37)
- Add usage examples and workflows for PLATEAU4 requirements ([#847](https://github.com/reearth/reearth-flow/pull/847)) [`50f09a`](https://github.com/reearth/reearth-flow/commit/50f09a)
- Implement AttributeFlattener processor for city GML attributes transformation ([#841](https://github.com/reearth/reearth-flow/pull/841)) [`30b65c`](https://github.com/reearth/reearth-flow/commit/30b65c)
- Impelemented Convex Hull constructor ([#836](https://github.com/reearth/reearth-flow/pull/836)) [`bc3da1`](https://github.com/reearth/reearth-flow/commit/bc3da1)
- Add zip functionality and compressOutput option to action schema ([#838](https://github.com/reearth/reearth-flow/pull/838)) [`162137`](https://github.com/reearth/reearth-flow/commit/162137)
- Enhance DirectoryDecompressor with codelists and schemas support in workflow and schema definitions ([#834](https://github.com/reearth/reearth-flow/pull/834)) [`4bf4ad`](https://github.com/reearth/reearth-flow/commit/4bf4ad)
- Simplify archive extraction logic and update schema parameters for DirectoryDecompressor ([#832](https://github.com/reearth/reearth-flow/pull/832)) [`e376fd`](https://github.com/reearth/reearth-flow/commit/e376fd)
- Add DirectoryDecompressor module and update related error handling ([#831](https://github.com/reearth/reearth-flow/pull/831)) [`b79a9c`](https://github.com/reearth/reearth-flow/commit/b79a9c)
- Add PLATEAU4 workflow examples and refactor file readers to accept byte content ([#828](https://github.com/reearth/reearth-flow/pull/828)) [`de402d`](https://github.com/reearth/reearth-flow/commit/de402d)
- Modify 3dtiles writer ([#821](https://github.com/reearth/reearth-flow/pull/821)) [`6f2727`](https://github.com/reearth/reearth-flow/commit/6f2727)
- Implement multi-threading support and optimize buffer flushing in MaxLodExtractor and FeatureLodFilter ([#820](https://github.com/reearth/reearth-flow/pull/820)) [`fd74f7`](https://github.com/reearth/reearth-flow/commit/fd74f7)
- Enhance MissingAttributeDetector with new output ports and update related workflows ([#814](https://github.com/reearth/reearth-flow/pull/814)) [`f7dfd8`](https://github.com/reearth/reearth-flow/commit/f7dfd8)
- Integrate MissingAttributeDetector and enhance ObjectListExtractor functionality ([#813](https://github.com/reearth/reearth-flow/pull/813)) [`f1189b`](https://github.com/reearth/reearth-flow/commit/f1189b)
- Add ObjectListExtractor for extracting object lists ([#805](https://github.com/reearth/reearth-flow/pull/805)) [`8c8d6a`](https://github.com/reearth/reearth-flow/commit/8c8d6a)
- Update dependencies to version 0.7.5 and add calamine support ([#798](https://github.com/reearth/reearth-flow/pull/798)) [`6475a0`](https://github.com/reearth/reearth-flow/commit/6475a0)
- Add GeoJSON support with reader implementation and schema updates ([#793](https://github.com/reearth/reearth-flow/pull/793)) [`ba34b4`](https://github.com/reearth/reearth-flow/commit/ba34b4)
- Enhance geojson conversion with 2D and 3D point, line, and polygon support ([#791](https://github.com/reearth/reearth-flow/pull/791)) [`055913`](https://github.com/reearth/reearth-flow/commit/055913)
- Update workflow configurations and dependencies for plateau4 XML validation ([#787](https://github.com/reearth/reearth-flow/pull/787)) [`7cb425`](https://github.com/reearth/reearth-flow/commit/7cb425)
- Add AttributeBulkArrayJoiner action and update workflow connections ([#783](https://github.com/reearth/reearth-flow/pull/783)) [`a1f3ce`](https://github.com/reearth/reearth-flow/commit/a1f3ce)
- Add AttributeBulkArrayJoiner processor for flattening features by attributes ([#781](https://github.com/reearth/reearth-flow/pull/781)) [`c9303b`](https://github.com/reearth/reearth-flow/commit/c9303b)
- Add attribute flattener processor with error handling ([#779](https://github.com/reearth/reearth-flow/pull/779)) [`7ade69`](https://github.com/reearth/reearth-flow/commit/7ade69)
- Improve error handling with more descriptive messages ([#776](https://github.com/reearth/reearth-flow/pull/776)) [`282a52`](https://github.com/reearth/reearth-flow/commit/282a52)
- Enhance plateau processor with city code extraction and metadata handling ([#773](https://github.com/reearth/reearth-flow/pull/773)) [`32c5a6`](https://github.com/reearth/reearth-flow/commit/32c5a6)
- Add FeatureWriter to support writing features in various formats ([#768](https://github.com/reearth/reearth-flow/pull/768)) [`dd7174`](https://github.com/reearth/reearth-flow/commit/dd7174)
- Add JSON support for feature reading and processing ([#767](https://github.com/reearth/reearth-flow/pull/767)) [`68bfa1`](https://github.com/reearth/reearth-flow/commit/68bfa1)
- Add FeatureDuplicateFilter to process and filter duplicate features ([#763](https://github.com/reearth/reearth-flow/pull/763)) [`e6d76f`](https://github.com/reearth/reearth-flow/commit/e6d76f)
- Update workflow paths and add new area-urf workflow ([#755](https://github.com/reearth/reearth-flow/pull/755)) [`24c09b`](https://github.com/reearth/reearth-flow/commit/24c09b)
- Add SinkFinishFailed event and handle it in processors ([#753](https://github.com/reearth/reearth-flow/pull/753)) [`bac9a2`](https://github.com/reearth/reearth-flow/commit/bac9a2)
- Integrate sevenz support for file extraction in action processor ([#751](https://github.com/reearth/reearth-flow/pull/751)) [`b13f7b`](https://github.com/reearth/reearth-flow/commit/b13f7b)
- Add sevenz module with decompression functionality and error handling ([#750](https://github.com/reearth/reearth-flow/pull/750)) [`ffe330`](https://github.com/reearth/reearth-flow/commit/ffe330)
- Add ProcessorFailed event and handle processor failure in event handler ([#747](https://github.com/reearth/reearth-flow/pull/747)) [`70848a`](https://github.com/reearth/reearth-flow/commit/70848a)
- Add Tiling module and update geometry slicing to include tile metadata ([#744](https://github.com/reearth/reearth-flow/pull/744)) [`8cfb88`](https://github.com/reearth/reearth-flow/commit/8cfb88)
- Update slicing logic and enhance attribute conversion in workflow configuration ([#742](https://github.com/reearth/reearth-flow/pull/742)) [`931b22`](https://github.com/reearth/reearth-flow/commit/931b22)
- Simplify FeatureLodFilter by removing unused LOD counters and update workflow configuration to include FeatureLodFilter action ([#741](https://github.com/reearth/reearth-flow/pull/741)) [`6a88c2`](https://github.com/reearth/reearth-flow/commit/6a88c2)
- Add AttributeFlattener and LodFilter modules, update error handling and workflow configuration ([#734](https://github.com/reearth/reearth-flow/pull/734)) [`815fda`](https://github.com/reearth/reearth-flow/commit/815fda)
- Enhance feature extraction and update workflow configuration with new actions ([#733](https://github.com/reearth/reearth-flow/pull/733)) [`87ac3d`](https://github.com/reearth/reearth-flow/commit/87ac3d)
- Update example feature transformer path and enhance error logging in forwarder ([#732](https://github.com/reearth/reearth-flow/pull/732)) [`3628d3`](https://github.com/reearth/reearth-flow/commit/3628d3)
- Add MaxLodExtractor processor and update related schemas ([#729](https://github.com/reearth/reearth-flow/pull/729)) [`61f8ea`](https://github.com/reearth/reearth-flow/commit/61f8ea)
- Update parameter_schema return type from RootSchema to Schema ([#727](https://github.com/reearth/reearth-flow/pull/727)) [`122394`](https://github.com/reearth/reearth-flow/commit/122394)
- Add plateau4 module and UDXFolderExtractor processor ([#709](https://github.com/reearth/reearth-flow/pull/709)) [`1dbba9`](https://github.com/reearth/reearth-flow/commit/1dbba9)
- Rename PLATEAU actions and modules to PLATEAU3 and reorganize structure ([#699](https://github.com/reearth/reearth-flow/pull/699)) [`ac87f4`](https://github.com/reearth/reearth-flow/commit/ac87f4)
- Implement NoopPubSub backend and refactor CloudPubSub integration ([#690](https://github.com/reearth/reearth-flow/pull/690)) [`2fa9ae`](https://github.com/reearth/reearth-flow/commit/2fa9ae)
- Add zip dependency and integrate FeatureCreator action in workflows ([#687](https://github.com/reearth/reearth-flow/pull/687)) [`908fab`](https://github.com/reearth/reearth-flow/commit/908fab)
- Enhance schema action command with language file support and i18n integration ([#682](https://github.com/reearth/reearth-flow/pull/682)) [`45b1b5`](https://github.com/reearth/reearth-flow/commit/45b1b5)
- Update example workflow path and enhance error messages… ([#676](https://github.com/reearth/reearth-flow/pull/676)) [`15cf56`](https://github.com/reearth/reearth-flow/commit/15cf56)
- Update plateau-gis-converter dependency to v0.7.0 and add support for Curve geometry type ([#668](https://github.com/reearth/reearth-flow/pull/668)) [`e852f7`](https://github.com/reearth/reearth-flow/commit/e852f7)
- Enhance GeometryLodFilter with target_lods parameter and update processing logic ([#665](https://github.com/reearth/reearth-flow/pull/665)) [`065775`](https://github.com/reearth/reearth-flow/commit/065775)
- Add transform_offset method to geometry types and update example workflow ([#661](https://github.com/reearth/reearth-flow/pull/661)) [`0e9fb1`](https://github.com/reearth/reearth-flow/commit/0e9fb1)
- Add GltfWriter module and integrate into action sink ([#656](https://github.com/reearth/reearth-flow/pull/656)) [`4b41d7`](https://github.com/reearth/reearth-flow/commit/4b41d7)
- Introduce GLTF module and refactor related components ([#654](https://github.com/reearth/reearth-flow/pull/654)) [`985f1e`](https://github.com/reearth/reearth-flow/commit/985f1e)
- Add Wasm action processor and integrate into workflow ([#652](https://github.com/reearth/reearth-flow/pull/652)) [`d4463e`](https://github.com/reearth/reearth-flow/commit/d4463e)
- Update example feature transformer workflow and enhance feature writer management ([#651](https://github.com/reearth/reearth-flow/pull/651)) [`817ea4`](https://github.com/reearth/reearth-flow/commit/817ea4)
- Add &#x60;WasmRuntimeExecutor&#x60; for attributes ([#636](https://github.com/reearth/reearth-flow/pull/636)) [`46ee93`](https://github.com/reearth/reearth-flow/commit/46ee93)
- Enhance CityGML reader and update example workflows ([#647](https://github.com/reearth/reearth-flow/pull/647)) [`0a273b`](https://github.com/reearth/reearth-flow/commit/0a273b)
- Add GeometryLodFilter for filtering geometry by LOD parameters ([#645](https://github.com/reearth/reearth-flow/pull/645)) [`5a8684`](https://github.com/reearth/reearth-flow/commit/5a8684)
- Introduce Lod module and enhance feature processing with global parameters ([#644](https://github.com/reearth/reearth-flow/pull/644)) [`6907b3`](https://github.com/reearth/reearth-flow/commit/6907b3)
- Add LogStreamEvent type and enhance logging with node handle support ([#643](https://github.com/reearth/reearth-flow/pull/643)) [`613dbb`](https://github.com/reearth/reearth-flow/commit/613dbb)
- Update workflow execution and adjust orientation condition in surface validator ([#641](https://github.com/reearth/reearth-flow/pull/641)) [`6fbf06`](https://github.com/reearth/reearth-flow/commit/6fbf06)
- Update metrics and tracing initialization with new exporters and dependencies ([#640](https://github.com/reearth/reearth-flow/pull/640)) [`f56b66`](https://github.com/reearth/reearth-flow/commit/f56b66)
- Introduce metadata module and enhance geometry handling ([#635](https://github.com/reearth/reearth-flow/pull/635)) [`ea69b8`](https://github.com/reearth/reearth-flow/commit/ea69b8)
- Update workflow and enhance attribute handling in metadata and feature processing ([#633](https://github.com/reearth/reearth-flow/pull/633)) [`628ad5`](https://github.com/reearth/reearth-flow/commit/628ad5)
- Update MVTWriter to support layer names and enhance buffer handling ([#632](https://github.com/reearth/reearth-flow/pull/632)) [`77e427`](https://github.com/reearth/reearth-flow/commit/77e427)
- Enhance Cesium3DTilesWriter with compiled parameters and improve buffer handling ([#628](https://github.com/reearth/reearth-flow/pull/628)) [`99e078`](https://github.com/reearth/reearth-flow/commit/99e078)
- Add MvtWriterFactory error and update workflow configurations for MVT processing ([#624](https://github.com/reearth/reearth-flow/pull/624)) [`4dc613`](https://github.com/reearth/reearth-flow/commit/4dc613)
- Update workflow and remove deprecated actions in YAML configurations ([#623](https://github.com/reearth/reearth-flow/pull/623)) [`0b8251`](https://github.com/reearth/reearth-flow/commit/0b8251)
- Integrate async-trait and enhance event logging functionality ([#620](https://github.com/reearth/reearth-flow/pull/620)) [`fd443f`](https://github.com/reearth/reearth-flow/commit/fd443f)
- Replace nusamai_mvt with tinymvt for tile ID handling and update dependencies ([#619](https://github.com/reearth/reearth-flow/pull/619)) [`e6f3a5`](https://github.com/reearth/reearth-flow/commit/e6f3a5)
- Add walkdir dependency and implement artifact upload functionality ([#614](https://github.com/reearth/reearth-flow/pull/614)) [`375ba5`](https://github.com/reearth/reearth-flow/commit/375ba5)
- Add job complete event schema and metadata updates ([#611](https://github.com/reearth/reearth-flow/pull/611)) [`46caff`](https://github.com/reearth/reearth-flow/commit/46caff)
- Add chrono dependency and enhance file handling in fs module ([#609](https://github.com/reearth/reearth-flow/pull/609)) [`54a6d1`](https://github.com/reearth/reearth-flow/commit/54a6d1)
- Add async_zip dependency and enhance error handling in file operations ([#608](https://github.com/reearth/reearth-flow/pull/608)) [`7f0b08`](https://github.com/reearth/reearth-flow/commit/7f0b08)
- Add artifactRootUrl to metadata schema and update related structures ([#607](https://github.com/reearth/reearth-flow/pull/607)) [`7b3724`](https://github.com/reearth/reearth-flow/commit/7b3724)
- Add attachTexture parameter for Cesium3DTilesWriter and update slicing logic ([#590](https://github.com/reearth/reearth-flow/pull/590)) [`6a109f`](https://github.com/reearth/reearth-flow/commit/6a109f)
- Add BulkAttributeRenamer processor ([#583](https://github.com/reearth/reearth-flow/pull/583)) [`72909a`](https://github.com/reearth/reearth-flow/commit/72909a)
- Add layer_name parameter to MVTWriter and update geometry handling ([#581](https://github.com/reearth/reearth-flow/pull/581)) [`26a896`](https://github.com/reearth/reearth-flow/commit/26a896)
- Enhance texture resolution handling and add distance per pixel calculations ([#572](https://github.com/reearth/reearth-flow/pull/572)) [`77d9fb`](https://github.com/reearth/reearth-flow/commit/77d9fb)
- Add transform_inplace method for various geometry types ([#571](https://github.com/reearth/reearth-flow/pull/571)) [`e4f8fa`](https://github.com/reearth/reearth-flow/commit/e4f8fa)
- Implement JSON logging format for action logger ([#570](https://github.com/reearth/reearth-flow/pull/570)) [`4f4cce`](https://github.com/reearth/reearth-flow/commit/4f4cce)
- Add sheet_name parameter to excel_write() ([#568](https://github.com/reearth/reearth-flow/pull/568)) [`6a36e5`](https://github.com/reearth/reearth-flow/commit/6a36e5)
- Update dependencies and clean up code structure for 3dtiles ([#565](https://github.com/reearth/reearth-flow/pull/565)) [`39ca4f`](https://github.com/reearth/reearth-flow/commit/39ca4f)
- Update nusamai dependencies to version 0.1.1 ([#563](https://github.com/reearth/reearth-flow/pull/563)) [`6789bc`](https://github.com/reearth/reearth-flow/commit/6789bc)
- Replace nusamai_geometry with flatgeom in Cargo.toml and source files ([#561](https://github.com/reearth/reearth-flow/pull/561)) [`6c8d97`](https://github.com/reearth/reearth-flow/commit/6c8d97)
- Update MVT handling and add error types ([#560](https://github.com/reearth/reearth-flow/pull/560)) [`4ea6a0`](https://github.com/reearth/reearth-flow/commit/4ea6a0)
- Add crossbeam libraries and update workflow examples ([#558](https://github.com/reearth/reearth-flow/pull/558)) [`379737`](https://github.com/reearth/reearth-flow/commit/379737)
- Enhance URI path handling with dynamic separator support ([#552](https://github.com/reearth/reearth-flow/pull/552)) [`f54e75`](https://github.com/reearth/reearth-flow/commit/f54e75)
- Update path handling to use platform-independent spearator ([#551](https://github.com/reearth/reearth-flow/pull/551)) [`7aff8c`](https://github.com/reearth/reearth-flow/commit/7aff8c)
- Enhance event handling and introduce new event types ([#548](https://github.com/reearth/reearth-flow/pull/548)) [`f66993`](https://github.com/reearth/reearth-flow/commit/f66993)
- Add event handling support and update dependencies ([#547](https://github.com/reearth/reearth-flow/pull/547)) [`33b5e7`](https://github.com/reearth/reearth-flow/commit/33b5e7)
- Update geometry processing with line intersection algor… ([#545](https://github.com/reearth/reearth-flow/pull/545)) [`1cea1f`](https://github.com/reearth/reearth-flow/commit/1cea1f)
- Implement conversions between geo_types and custom geometry types ([#544](https://github.com/reearth/reearth-flow/pull/544)) [`5257ad`](https://github.com/reearth/reearth-flow/commit/5257ad)
- Refactor geometry handling for async writes ([#543](https://github.com/reearth/reearth-flow/pull/543)) [`eebfc4`](https://github.com/reearth/reearth-flow/commit/eebfc4)
- Update working directory in release quality checker and improve polygon equality checks ([#541](https://github.com/reearth/reearth-flow/pull/541)) [`c57f23`](https://github.com/reearth/reearth-flow/commit/c57f23)
- Improve logging functionality and add slow action logger ([#540](https://github.com/reearth/reearth-flow/pull/540)) [`fc05c3`](https://github.com/reearth/reearth-flow/commit/fc05c3)
- Refactor workflow actions to remove Noop actions and enhance result file creation ([#535](https://github.com/reearth/reearth-flow/pull/535)) [`2be2b4`](https://github.com/reearth/reearth-flow/commit/2be2b4)
- Optimize feature merging and update workflow for area overlap processing ([#534](https://github.com/reearth/reearth-flow/pull/534)) [`65380c`](https://github.com/reearth/reearth-flow/commit/65380c)
- Add methods to convert feature attributes to map and create context from node ([#532](https://github.com/reearth/reearth-flow/pull/532)) [`6114c0`](https://github.com/reearth/reearth-flow/commit/6114c0)
- Change module visibility to crate-level for action processor components ([#531](https://github.com/reearth/reearth-flow/pull/531)) [`863856`](https://github.com/reearth/reearth-flow/commit/863856)
- Add zstd compression support for geometry attributes ([#530](https://github.com/reearth/reearth-flow/pull/530)) [`f6c4b4`](https://github.com/reearth/reearth-flow/commit/f6c4b4)
- Enhance LineOnLineOverlayer to support geometry features and improve attribute handling ([#529](https://github.com/reearth/reearth-flow/pull/529)) [`78d917`](https://github.com/reearth/reearth-flow/commit/78d917)
- Add rstar dependency and update project cache directory… ([#528](https://github.com/reearth/reearth-flow/pull/528)) [`24f32d`](https://github.com/reearth/reearth-flow/commit/24f32d)
- Implement action factories and main workflow logic ([#522](https://github.com/reearth/reearth-flow/pull/522)) [`a3dec7`](https://github.com/reearth/reearth-flow/commit/a3dec7)

#### 🔧 Bug Fixes

- Fix boolean operations by replacing sweep algorithm with iOverlay ([#1692](https://github.com/reearth/reearth-flow/pull/1692)) [`48d76d`](https://github.com/reearth/reearth-flow/commit/48d76d)
- Remove duplicate &[#39](https://github.com/reearth/reearth-flow/pull/39);bldg&[#39](https://github.com/reearth/reearth-flow/pull/39); from output filename in conv-bldg workflow ([#1687](https://github.com/reearth/reearth-flow/pull/1687)) [`5b0c4f`](https://github.com/reearth/reearth-flow/commit/5b0c4f)
- Plateau-gis-converter update, feature reader fix, feature sorter fix ([#1669](https://github.com/reearth/reearth-flow/pull/1669)) [`62e523`](https://github.com/reearth/reearth-flow/commit/62e523)
- Clipper inside checking if a feature overlaps ALL boundaries ([#1663](https://github.com/reearth/reearth-flow/pull/1663)) [`95b6b7`](https://github.com/reearth/reearth-flow/commit/95b6b7)
- Skip feature writer creation for Source→Processor edges ([#1662](https://github.com/reearth/reearth-flow/pull/1662)) [`8c0856`](https://github.com/reearth/reearth-flow/commit/8c0856)
- Some reader nodes not producing intermediate data ([#1660](https://github.com/reearth/reearth-flow/pull/1660)) [`a13269`](https://github.com/reearth/reearth-flow/commit/a13269)
- Ensure 2D shapefile shapes create 2D geometry ([#1654](https://github.com/reearth/reearth-flow/pull/1654)) [`e0f5d7`](https://github.com/reearth/reearth-flow/commit/e0f5d7)
- Add sqlite3 to the worker container dependencies [`0ce217`](https://github.com/reearth/reearth-flow/commit/0ce217)
- Add 3d tiles writer in transportation workflow and unify draco compression parameter ([#1622](https://github.com/reearth/reearth-flow/pull/1622)) [`8a5e3e`](https://github.com/reearth/reearth-flow/commit/8a5e3e)
- Save Reader intermediate data to the same dir as others ([#1606](https://github.com/reearth/reearth-flow/pull/1606)) [`80f4b0`](https://github.com/reearth/reearth-flow/commit/80f4b0)
- Fixed SolidBoundaryValidator ([#1601](https://github.com/reearth/reearth-flow/pull/1601)) [`bb68e0`](https://github.com/reearth/reearth-flow/commit/bb68e0)
- Add FlowGeometry2D support to MVTWriter and fix Dissolver ([#1597](https://github.com/reearth/reearth-flow/pull/1597)) [`7487f8`](https://github.com/reearth/reearth-flow/commit/7487f8)
- Fix MVT writer with multi-layer tiles ([#1593](https://github.com/reearth/reearth-flow/pull/1593)) [`bb0481`](https://github.com/reearth/reearth-flow/commit/bb0481)
- Avoid nested Tokio runtime by using std::thread for HTTP requests ([#1590](https://github.com/reearth/reearth-flow/pull/1590)) [`d03771`](https://github.com/reearth/reearth-flow/commit/d03771)
- Update Python installation to use python3 instead of python3.11 [`4e8481`](https://github.com/reearth/reearth-flow/commit/4e8481)
- Fix data-convert 02-tran-rwy-trk-squr-wwy workflow ([#1548](https://github.com/reearth/reearth-flow/pull/1548)) [`86756e`](https://github.com/reearth/reearth-flow/commit/86756e)
- Correct feature_type extraction for nested CityGML elements ([#1570](https://github.com/reearth/reearth-flow/pull/1570)) [`350ccf`](https://github.com/reearth/reearth-flow/commit/350ccf)
- ObjReader - material_file type from string to expression ([#1564](https://github.com/reearth/reearth-flow/pull/1564)) [`72bfdc`](https://github.com/reearth/reearth-flow/commit/72bfdc)
- Enhance dedent function to ignore comment-only lines in PythonScriptProcessor ([#1543](https://github.com/reearth/reearth-flow/pull/1543)) [`227a41`](https://github.com/reearth/reearth-flow/commit/227a41)
- Preserve trailing newlines in dedent function and add tests ([#1538](https://github.com/reearth/reearth-flow/pull/1538)) [`308bf5`](https://github.com/reearth/reearth-flow/commit/308bf5)
- Add dedent function to clean up user script indentation on PythonScriptProcessor ([#1537](https://github.com/reearth/reearth-flow/pull/1537)) [`b58ad6`](https://github.com/reearth/reearth-flow/commit/b58ad6)
- Simplify polygon parsing logic in geoPackageReader and improve error handling ([#1536](https://github.com/reearth/reearth-flow/pull/1536)) [`244113`](https://github.com/reearth/reearth-flow/commit/244113)
- Normalize log level to uppercase and change displayMessage to message ([#1521](https://github.com/reearth/reearth-flow/pull/1521)) [`54d69f`](https://github.com/reearth/reearth-flow/commit/54d69f)
- Temporarily disable tile processing in GeoPackageReader ([#1460](https://github.com/reearth/reearth-flow/pull/1460)) [`114d25`](https://github.com/reearth/reearth-flow/commit/114d25)
- Add Python action processor support to worker ([#1451](https://github.com/reearth/reearth-flow/pull/1451)) [`db59cb`](https://github.com/reearth/reearth-flow/commit/db59cb)
- CityGML reader fix for the flatten option ([#1456](https://github.com/reearth/reearth-flow/pull/1456)) [`f7cdbf`](https://github.com/reearth/reearth-flow/commit/f7cdbf)
- Csv tests for unit tests and some output file renamings ([#1438](https://github.com/reearth/reearth-flow/pull/1438)) [`c6cfbf`](https://github.com/reearth/reearth-flow/commit/c6cfbf)
- Rename GML file path attribute to gmlPath ([#1390](https://github.com/reearth/reearth-flow/pull/1390)) [`75e5cb`](https://github.com/reearth/reearth-flow/commit/75e5cb)
- Resolve job failure in cloud environment by using &#x60;workerArtifactPath&#x60; ([#1379](https://github.com/reearth/reearth-flow/pull/1379)) [`95b45f`](https://github.com/reearth/reearth-flow/commit/95b45f)
- Expression fallback ([#1317](https://github.com/reearth/reearth-flow/pull/1317)) [`b2a930`](https://github.com/reearth/reearth-flow/commit/b2a930)
- Fix quality-check workflow for bldg ([#1309](https://github.com/reearth/reearth-flow/pull/1309)) [`75c9fe`](https://github.com/reearth/reearth-flow/commit/75c9fe)
- Prevent duplicate ports in ChannelManager sender_port mapping ([#1298](https://github.com/reearth/reearth-flow/pull/1298)) [`f261c8`](https://github.com/reearth/reearth-flow/commit/f261c8)
- Bugfix for remove_lod ([#1296](https://github.com/reearth/reearth-flow/pull/1296)) [`d23e8e`](https://github.com/reearth/reearth-flow/commit/d23e8e)
- Revert stdout log event publishing support ([#1263](https://github.com/reearth/reearth-flow/pull/1263)) [`895fc7`](https://github.com/reearth/reearth-flow/commit/895fc7)
- Missing action parameters ([#1277](https://github.com/reearth/reearth-flow/pull/1277)) [`7db481`](https://github.com/reearth/reearth-flow/commit/7db481)
- Remove unnecessary actions for writing maxLod CSV file ([#1255](https://github.com/reearth/reearth-flow/pull/1255)) [`21a95e`](https://github.com/reearth/reearth-flow/commit/21a95e)
- Fix PLATEAU data-conversion workflow for buildings ([#1246](https://github.com/reearth/reearth-flow/pull/1246)) [`fecc41`](https://github.com/reearth/reearth-flow/commit/fecc41)
- Fix &[#39](https://github.com/reearth/reearth-flow/pull/39);Action not found: WasmRuntimeExecutor&[#39](https://github.com/reearth/reearth-flow/pull/39); error for worker ([#1203](https://github.com/reearth/reearth-flow/pull/1203)) [`fa0f12`](https://github.com/reearth/reearth-flow/commit/fa0f12)
- Race condition in node status event propagation ([#1112](https://github.com/reearth/reearth-flow/pull/1112)) [`5d9a12`](https://github.com/reearth/reearth-flow/commit/5d9a12)
- Sink_node and event_handle fmt ([#1108](https://github.com/reearth/reearth-flow/pull/1108)) [`db2288`](https://github.com/reearth/reearth-flow/commit/db2288)
- Correct coordinate order in geojson point creation functions ([#1044](https://github.com/reearth/reearth-flow/pull/1044)) [`e8934c`](https://github.com/reearth/reearth-flow/commit/e8934c)
- Correct coordinate order in geojson conversion and refactor GmlGeometry implementation ([#1043](https://github.com/reearth/reearth-flow/pull/1043)) [`dc8f7e`](https://github.com/reearth/reearth-flow/commit/dc8f7e)
- Update action log and feature writer disable logic to use string comparison ([#1012](https://github.com/reearth/reearth-flow/pull/1012)) [`101bbe`](https://github.com/reearth/reearth-flow/commit/101bbe)
- Adjust thread pool size calculation for FeatureCityGmlReader ([#899](https://github.com/reearth/reearth-flow/pull/899)) [`589ae4`](https://github.com/reearth/reearth-flow/commit/589ae4)
- Update parameter_schema return type to RootSchema for consistency ([#738](https://github.com/reearth/reearth-flow/pull/738)) [`c37e24`](https://github.com/reearth/reearth-flow/commit/c37e24)
- Remove unused routing ports from actions and update asset download logic ([#689](https://github.com/reearth/reearth-flow/pull/689)) [`fffa0a`](https://github.com/reearth/reearth-flow/commit/fffa0a)
- Update texture handling and change example workflow path ([#680](https://github.com/reearth/reearth-flow/pull/680)) [`a65cf2`](https://github.com/reearth/reearth-flow/commit/a65cf2)
- Rename ACTION_LOG_DISABLE to FLOW_RUNTIME_ACTION_LOG_DISABLE and update related logic ([#673](https://github.com/reearth/reearth-flow/pull/673)) [`cf1e6b`](https://github.com/reearth/reearth-flow/commit/cf1e6b)
- Optimize MVTWriter geometry processing and update workflow configurations ([#669](https://github.com/reearth/reearth-flow/pull/669)) [`409d21`](https://github.com/reearth/reearth-flow/commit/409d21)
- Update workflow paths and output handling in feature transformer ([#593](https://github.com/reearth/reearth-flow/pull/593)) [`f12cbf`](https://github.com/reearth/reearth-flow/commit/f12cbf)
- Refactor fn write_excel() to use a title map for columns ([#566](https://github.com/reearth/reearth-flow/pull/566)) [`cc83c2`](https://github.com/reearth/reearth-flow/commit/cc83c2)

#### 📖 Documentation

- Update engine&#x2F;README.md ([#1492](https://github.com/reearth/reearth-flow/pull/1492)) [`ec15b6`](https://github.com/reearth/reearth-flow/commit/ec15b6)
- Fix typo [`c74213`](https://github.com/reearth/reearth-flow/commit/c74213)
- Improve explanation for schema file generation command ([#1196](https://github.com/reearth/reearth-flow/pull/1196)) [`164e33`](https://github.com/reearth/reearth-flow/commit/164e33)
- Add clipper example [`bd7c4e`](https://github.com/reearth/reearth-flow/commit/bd7c4e)

#### ⚡️ Performance

- Streamline thread handling and enhance join functionality in DAG executor ([#1589](https://github.com/reearth/reearth-flow/pull/1589)) [`ce6dcd`](https://github.com/reearth/reearth-flow/commit/ce6dcd)

#### ✨ Refactor

- Revert clipper changes ([#1664](https://github.com/reearth/reearth-flow/pull/1664)) [`f8dd9c`](https://github.com/reearth/reearth-flow/commit/f8dd9c)
- ProcessorNode ([#1656](https://github.com/reearth/reearth-flow/pull/1656)) [`023ce2`](https://github.com/reearth/reearth-flow/commit/023ce2)
- Geometry enums in csv reader and writer ([#1655](https://github.com/reearth/reearth-flow/pull/1655)) [`b7d1c3`](https://github.com/reearth/reearth-flow/commit/b7d1c3)
- Enhance shapefile reading with .shx support and improved logging ([#1651](https://github.com/reearth/reearth-flow/pull/1651)) [`6b9404`](https://github.com/reearth/reearth-flow/commit/6b9404)
- Improve CsvReader and CsvWriter parameters ([#1641](https://github.com/reearth/reearth-flow/pull/1641)) [`fec9a5`](https://github.com/reearth/reearth-flow/commit/fec9a5)
- Migrate FileReader and FileWriter to format-specific readers&#x2F;writers ([#1599](https://github.com/reearth/reearth-flow/pull/1599)) [`f7e931`](https://github.com/reearth/reearth-flow/commit/f7e931)
- Extract {Xml, Json, Excel}Writer from FileWriter as separate actions ([#1519](https://github.com/reearth/reearth-flow/pull/1519)) [`fde5dd`](https://github.com/reearth/reearth-flow/commit/fde5dd)
- Extract CsvWriter from FileWriter as separate action ([#1501](https://github.com/reearth/reearth-flow/pull/1501)) [`25663c`](https://github.com/reearth/reearth-flow/commit/25663c)
- Extract JsonReader and CityGmlReader from FileReader as separate actions ([#1500](https://github.com/reearth/reearth-flow/pull/1500)) [`5dc098`](https://github.com/reearth/reearth-flow/commit/5dc098)
- Rename actions for consistency ([#1497](https://github.com/reearth/reearth-flow/pull/1497)) [`67633b`](https://github.com/reearth/reearth-flow/commit/67633b)
- Merge surface validator files ([#1466](https://github.com/reearth/reearth-flow/pull/1466)) [`250c5a`](https://github.com/reearth/reearth-flow/commit/250c5a)
- Refactor port names to camelCase ([#1310](https://github.com/reearth/reearth-flow/pull/1310)) [`519ab3`](https://github.com/reearth/reearth-flow/commit/519ab3)
- Extract GeoJsonReader and CsvReader from FileReader as separate actions ([#1192](https://github.com/reearth/reearth-flow/pull/1192)) [`bf4a31`](https://github.com/reearth/reearth-flow/commit/bf4a31)
- Fix clippy warnings ([#1193](https://github.com/reearth/reearth-flow/pull/1193)) [`40a3fa`](https://github.com/reearth/reearth-flow/commit/40a3fa)
- Simplify test case vector initialization and mesh ([#1118](https://github.com/reearth/reearth-flow/pull/1118)) [`04305c`](https://github.com/reearth/reearth-flow/commit/04305c)
- Change visibility of factory structs and types to improve encapsulation ([#974](https://github.com/reearth/reearth-flow/pull/974)) [`90ed71`](https://github.com/reearth/reearth-flow/commit/90ed71)
- Change visibility of factory and struct definitions to private ([#971](https://github.com/reearth/reearth-flow/pull/971)) [`c20d34`](https://github.com/reearth/reearth-flow/commit/c20d34)
- Remove channels module and update references; increment version numbers ([#879](https://github.com/reearth/reearth-flow/pull/879)) [`f0c812`](https://github.com/reearth/reearth-flow/commit/f0c812)
- Remove unused coordinate system setter module and related references ([#875](https://github.com/reearth/reearth-flow/pull/875)) [`9d8ead`](https://github.com/reearth/reearth-flow/commit/9d8ead)
- Remove deprecated example scripts and update attributes ([#845](https://github.com/reearth/reearth-flow/pull/845)) [`cd4152`](https://github.com/reearth/reearth-flow/commit/cd4152)
- Reorganize Dockerfiles and update paths for better structure ([#596](https://github.com/reearth/reearth-flow/pull/596)) [`2c230a`](https://github.com/reearth/reearth-flow/commit/2c230a)
- Optimize feature writing performance ([#592](https://github.com/reearth/reearth-flow/pull/592)) [`055451`](https://github.com/reearth/reearth-flow/commit/055451)
- Update FileWriter to use compiled parameters and im… ([#588](https://github.com/reearth/reearth-flow/pull/588)) [`4f143c`](https://github.com/reearth/reearth-flow/commit/4f143c)
- Update parameter names and enhance CityGML processing ([#587](https://github.com/reearth/reearth-flow/pull/587)) [`122889`](https://github.com/reearth/reearth-flow/commit/122889)
- Replace sender with buffer in MVTWriter and update … ([#585](https://github.com/reearth/reearth-flow/pull/585)) [`adffad`](https://github.com/reearth/reearth-flow/commit/adffad)
- Remove SinkFlushed event and update MVTWriter to use channels for processing [`40a4d1`](https://github.com/reearth/reearth-flow/commit/40a4d1)
- Simplify geometry type handling and update dependencies to v0.2.0 ([#577](https://github.com/reearth/reearth-flow/pull/577)) [`77e77d`](https://github.com/reearth/reearth-flow/commit/77e77d)

#### 🧪 Testing

- Fix flaky CI tests for XML schema fetching ([#1681](https://github.com/reearth/reearth-flow/pull/1681)) [`aa8f72`](https://github.com/reearth/reearth-flow/commit/aa8f72)
- Add unit tests for &#x60;common&#x60; quality check workflows ([#1671](https://github.com/reearth/reearth-flow/pull/1671)) [`f1664c`](https://github.com/reearth/reearth-flow/commit/f1664c)
- Add PLATEAU citymodel test data for Tamana city (43206) ([#1634](https://github.com/reearth/reearth-flow/pull/1634)) [`813ff0`](https://github.com/reearth/reearth-flow/commit/813ff0)
- Rename test ([#1496](https://github.com/reearth/reearth-flow/pull/1496)) [`24216f`](https://github.com/reearth/reearth-flow/commit/24216f)
- Rename testdata directory [`60b4ce`](https://github.com/reearth/reearth-flow/commit/60b4ce)
- Add SurfaceValidator3D and unit tests for workflows ([#1447](https://github.com/reearth/reearth-flow/pull/1447)) [`30382d`](https://github.com/reearth/reearth-flow/commit/30382d)
- Add test data for PLATEAU quality-check workflows ([#1368](https://github.com/reearth/reearth-flow/pull/1368)) [`e62438`](https://github.com/reearth/reearth-flow/commit/e62438)
- Refactor engine tests (minor changes) ([#1301](https://github.com/reearth/reearth-flow/pull/1301)) [`64803a`](https://github.com/reearth/reearth-flow/commit/64803a)
- Fix broken example demonstrating the WasmExecutor+Python action ([#1198](https://github.com/reearth/reearth-flow/pull/1198)) [`3a8f61`](https://github.com/reearth/reearth-flow/commit/3a8f61)

#### Miscellaneous Tasks

- Update dependencies and Rust version to 1.91 ([#1691](https://github.com/reearth/reearth-flow/pull/1691)) [`3577fd`](https://github.com/reearth/reearth-flow/commit/3577fd)
- Update function signatures to use lifetime annotations for better clarity ([#1684](https://github.com/reearth/reearth-flow/pull/1684)) [`f5321e`](https://github.com/reearth/reearth-flow/commit/f5321e)
- Add LICENSE files for bundled XML schemas ([#1682](https://github.com/reearth/reearth-flow/pull/1682)) [`c702a5`](https://github.com/reearth/reearth-flow/commit/c702a5)
- Add wait-timeout dependency and implement timeout handling in Python script execution ([#1528](https://github.com/reearth/reearth-flow/pull/1528)) [`678647`](https://github.com/reearth/reearth-flow/commit/678647)
- Add new cargo-make sub-command for generating &#x60;yaml-include&#x60;d workflow files ([#1546](https://github.com/reearth/reearth-flow/pull/1546)) [`7e7337`](https://github.com/reearth/reearth-flow/commit/7e7337)
- Add sub-command for workflow testing ([#1489](https://github.com/reearth/reearth-flow/pull/1489)) [`e8a853`](https://github.com/reearth/reearth-flow/commit/e8a853)
- Remove WASM action processor references and dependencies ([#1413](https://github.com/reearth/reearth-flow/pull/1413)) [`58861a`](https://github.com/reearth/reearth-flow/commit/58861a)
- Shapefile reading logic to group components and skip unwanted files ([#1372](https://github.com/reearth/reearth-flow/pull/1372)) [`d83477`](https://github.com/reearth/reearth-flow/commit/d83477)
- Fix minor issues ([#1294](https://github.com/reearth/reearth-flow/pull/1294)) [`034e0f`](https://github.com/reearth/reearth-flow/commit/034e0f)
- Fix clippy warnings ([#1253](https://github.com/reearth/reearth-flow/pull/1253)) [`bb0839`](https://github.com/reearth/reearth-flow/commit/bb0839)
- Add 01-bldg.yml ([#1247](https://github.com/reearth/reearth-flow/pull/1247)) [`ddb689`](https://github.com/reearth/reearth-flow/commit/ddb689)
- Add simple flush mechanism in eventhub [FLOW-BE-116] ([#1110](https://github.com/reearth/reearth-flow/pull/1110)) [`d74ccd`](https://github.com/reearth/reearth-flow/commit/d74ccd)
- Reorganize BASE_SCHEMA_KEYS and add missing attributes ([#1083](https://github.com/reearth/reearth-flow/pull/1083)) [`408521`](https://github.com/reearth/reearth-flow/commit/408521)
- Update package versions and add working directory configuration ([#1059](https://github.com/reearth/reearth-flow/pull/1059)) [`624e7f`](https://github.com/reearth/reearth-flow/commit/624e7f)
- Adjust RAYON_NUM_THREADS calculation to improve thread utilization ([#1021](https://github.com/reearth/reearth-flow/pull/1021)) [`c9ea7f`](https://github.com/reearth/reearth-flow/commit/c9ea7f)
- Update dependencies and improve telemetry initialization ([#1008](https://github.com/reearth/reearth-flow/pull/1008)) [`251c13`](https://github.com/reearth/reearth-flow/commit/251c13)
- Update version numbers to 0.0.34 for multiple packages and improve group_by handling in GeoJsonWriter and ShapefileWriter ([#1000](https://github.com/reearth/reearth-flow/pull/1000)) [`7bebc1`](https://github.com/reearth/reearth-flow/commit/7bebc1)
- Update version numbers and add DomainOfDefinitionValidator processor ([#996](https://github.com/reearth/reearth-flow/pull/996)) [`9c4f6b`](https://github.com/reearth/reearth-flow/commit/9c4f6b)
- Bump version numbers to 0.0.21 and 0.0.22 ([#959](https://github.com/reearth/reearth-flow/pull/959)) [`9e60b5`](https://github.com/reearth/reearth-flow/commit/9e60b5)
- Update atlas-packer dependency to version v0.0.2 ([#827](https://github.com/reearth/reearth-flow/pull/827)) [`eef82f`](https://github.com/reearth/reearth-flow/commit/eef82f)
- Update dependencies in Cargo.toml to latest versions ([#823](https://github.com/reearth/reearth-flow/pull/823)) [`31a44c`](https://github.com/reearth/reearth-flow/commit/31a44c)
- Bump external crates ([#799](https://github.com/reearth/reearth-flow/pull/799)) [`86d091`](https://github.com/reearth/reearth-flow/commit/86d091)
- Remove unused Metakey references and update dependencies ([#788](https://github.com/reearth/reearth-flow/pull/788)) [`318cb5`](https://github.com/reearth/reearth-flow/commit/318cb5)
- Update dependencies to latest versions in Cargo.toml ([#736](https://github.com/reearth/reearth-flow/pull/736)) [`31147b`](https://github.com/reearth/reearth-flow/commit/31147b)
- Rename maxLod to upToLod and remove unused properties ([#718](https://github.com/reearth/reearth-flow/pull/718)) [`a90a30`](https://github.com/reearth/reearth-flow/commit/a90a30)
- Modify examples directory structure ([#706](https://github.com/reearth/reearth-flow/pull/706)) [`cabf16`](https://github.com/reearth/reearth-flow/commit/cabf16)
- Update rhai dependency to version 1.20.1 ([#703](https://github.com/reearth/reearth-flow/pull/703)) [`0f9a79`](https://github.com/reearth/reearth-flow/commit/0f9a79)
- Bump dependencies ([#702](https://github.com/reearth/reearth-flow/pull/702)) [`f9ab24`](https://github.com/reearth/reearth-flow/commit/f9ab24)
- Add runtime environment variables section to README ([#678](https://github.com/reearth/reearth-flow/pull/678)) [`d0d638`](https://github.com/reearth/reearth-flow/commit/d0d638)
- Update Rust version to 1.83 and adjust Dockerfiles ([#667](https://github.com/reearth/reearth-flow/pull/667)) [`785696`](https://github.com/reearth/reearth-flow/commit/785696)
- Add ExampleTranXLinkChecker workflow configuration ([#662](https://github.com/reearth/reearth-flow/pull/662)) [`2f5979`](https://github.com/reearth/reearth-flow/commit/2f5979)
- Update plateau-gis-converter dependency to v0.5.2 and modify example workflow ([#648](https://github.com/reearth/reearth-flow/pull/648)) [`fcf375`](https://github.com/reearth/reearth-flow/commit/fcf375)
- Update GeometryLodFilter to allow min_lod of 0 and enhance workflow examples ([#646](https://github.com/reearth/reearth-flow/pull/646)) [`262719`](https://github.com/reearth/reearth-flow/commit/262719)
- Update folder and file path reader names and add new data conversion workflow ([#631](https://github.com/reearth/reearth-flow/pull/631)) [`8616ca`](https://github.com/reearth/reearth-flow/commit/8616ca)
- Update .gitignore to include metadata.json and remove obsolete metadata.json file ([#625](https://github.com/reearth/reearth-flow/pull/625)) [`55a96d`](https://github.com/reearth/reearth-flow/commit/55a96d)
- Update dependencies in Cargo.toml to latest versions ([#606](https://github.com/reearth/reearth-flow/pull/606)) [`2edb44`](https://github.com/reearth/reearth-flow/commit/2edb44)
- Update Rust version to 1.82 and refine error handling in BulkAttributeRenamer ([#584](https://github.com/reearth/reearth-flow/pull/584)) [`a8b7b3`](https://github.com/reearth/reearth-flow/commit/a8b7b3)
- Update dependencies and add sample.xlsx to .gitignore ([#569](https://github.com/reearth/reearth-flow/pull/569)) [`cf8e1c`](https://github.com/reearth/reearth-flow/commit/cf8e1c)
- Bump external libraries ([#555](https://github.com/reearth/reearth-flow/pull/555)) [`29e5b8`](https://github.com/reearth/reearth-flow/commit/29e5b8)
- Refactor workflow parsing to use &#x60;try_from&#x60; instead o &#x60;try_from_str&#x60; ([#550](https://github.com/reearth/reearth-flow/pull/550)) [`66f1c5`](https://github.com/reearth/reearth-flow/commit/66f1c5)
- Remove macOS target from release quality checker workflow ([#546](https://github.com/reearth/reearth-flow/pull/546)) [`193bfe`](https://github.com/reearth/reearth-flow/commit/193bfe)
- Update dependencies and improve workspace configuration ([#542](https://github.com/reearth/reearth-flow/pull/542)) [`48952d`](https://github.com/reearth/reearth-flow/commit/48952d)
- Update quality check workflows and adjust UI layout ([#539](https://github.com/reearth/reearth-flow/pull/539)) [`cf8b94`](https://github.com/reearth/reearth-flow/commit/cf8b94)
- Bump external crates for engine ([#523](https://github.com/reearth/reearth-flow/pull/523)) [`8e52d2`](https://github.com/reearth/reearth-flow/commit/8e52d2)
- Rename directory name ([#521](https://github.com/reearth/reearth-flow/pull/521)) [`67ab80`](https://github.com/reearth/reearth-flow/commit/67ab80)

### engine&#x2F;api

#### 🚀 Features

- Intermediate data should also be saved post Reader ([#1582](https://github.com/reearth/reearth-flow/pull/1582)) [`8494c4`](https://github.com/reearth/reearth-flow/commit/8494c4)

### fix

#### ui

- Removed shortcut for subworkflow on selection ([#844](https://github.com/reearth/reearth-flow/pull/844)) [`1f1755`](https://github.com/reearth/reearth-flow/commit/1f1755)

### gcp-auth


### geometry

#### 🚀 Features

- Enhance CityGML processing for non-building features and add support for additional polygons ([#1694](https://github.com/reearth/reearth-flow/pull/1694)) [`cac3c1`](https://github.com/reearth/reearth-flow/commit/cac3c1)
- Add geojson conversion module ([#439](https://github.com/reearth/reearth-flow/pull/439)) [`3b3957`](https://github.com/reearth/reearth-flow/commit/3b3957)
- Add ClipperFactory and Clipper to handle geometry division ([#338](https://github.com/reearth/reearth-flow/pull/338)) [`bd810c`](https://github.com/reearth/reearth-flow/commit/bd810c)
- Add check_coord_is_not_finite function ([#262](https://github.com/reearth/reearth-flow/pull/262)) [`1bcf29`](https://github.com/reearth/reearth-flow/commit/1bcf29)

#### 🔧 Bug Fixes

- Improve elevation expression evaluation and handle 2D solids gracefully ([#1652](https://github.com/reearth/reearth-flow/pull/1652)) [`90b233`](https://github.com/reearth/reearth-flow/commit/90b233)

#### ✨ Refactor

- Remove CityGmlGeometryLodFilter and related files ([#664](https://github.com/reearth/reearth-flow/pull/664)) [`ed2c64`](https://github.com/reearth/reearth-flow/commit/ed2c64)

### go


### i18n

#### 🔧 Bug Fixes

- Update localization keys for default and port in multiple languages [`11e5ff`](https://github.com/reearth/reearth-flow/commit/11e5ff)

### log

#### 🔧 Bug Fixes

- Update LogInteractor to include job repository and enhance job status monitoring ([#1280](https://github.com/reearth/reearth-flow/pull/1280)) [`5899f9`](https://github.com/reearth/reearth-flow/commit/5899f9)

### log-subscriber

#### 🚀 Features

- Create subscriber ([#735](https://github.com/reearth/reearth-flow/pull/735)) [`4589d4`](https://github.com/reearth/reearth-flow/commit/4589d4)

### logging

#### 🚀 Features

- Add JSON logging support and include tracing-serde dependency ([#617](https://github.com/reearth/reearth-flow/pull/617)) [`c454b8`](https://github.com/reearth/reearth-flow/commit/c454b8)

### lwebsocket

#### 🚀 Features

- Enhance logging with info level messages for document operations and connection management ([#1355](https://github.com/reearth/reearth-flow/pull/1355)) [`4c5959`](https://github.com/reearth/reearth-flow/commit/4c5959)

### plateau

#### 🚀 Features

- Plateau4 qc 02 format check ([#1423](https://github.com/reearth/reearth-flow/pull/1423)) [`fa0c41`](https://github.com/reearth/reearth-flow/commit/fa0c41)
- Plateau4 qc 02 ref checks and geomtery type checks ([#1386](https://github.com/reearth/reearth-flow/pull/1386)) [`babd5f`](https://github.com/reearth/reearth-flow/commit/babd5f)

### pubsub

#### 🚀 Features

- Implement pubsub module with message handling and error management ([#602](https://github.com/reearth/reearth-flow/pull/602)) [`d4c630`](https://github.com/reearth/reearth-flow/commit/d4c630)

### redis

#### Miscellaneous Tasks

- Migrate bb8 to deadpool   [FLOW-BE-107] ([#1095](https://github.com/reearth/reearth-flow/pull/1095)) [`d10068`](https://github.com/reearth/reearth-flow/commit/d10068)

### refactor

#### 🔧 Bug Fixes

- Remove infobox and adjust map zoom ([#1287](https://github.com/reearth/reearth-flow/pull/1287)) [`1b61e6`](https://github.com/reearth/reearth-flow/commit/1b61e6)

### release


### runtime

#### 🔧 Bug Fixes

- Update workflow paths and enhance timeout settings for better performance ([#819](https://github.com/reearth/reearth-flow/pull/819)) [`680952`](https://github.com/reearth/reearth-flow/commit/680952)

### storage

#### 🚀 Features

- Add buffered updates and batch upload for GCS storage ([#965](https://github.com/reearth/reearth-flow/pull/965)) [`0d91e8`](https://github.com/reearth/reearth-flow/commit/0d91e8)
- Add projects prefix for GCS object storage ([#955](https://github.com/reearth/reearth-flow/pull/955)) [`c691b9`](https://github.com/reearth/reearth-flow/commit/c691b9)

### subscriber

#### 🚀 Features

- Add user-facing log subscription support [FLOW-BE-153] ([#1331](https://github.com/reearth/reearth-flow/pull/1331)) [`16e15d`](https://github.com/reearth/reearth-flow/commit/16e15d)
- Node status subscriber ([#1105](https://github.com/reearth/reearth-flow/pull/1105)) [`0363d0`](https://github.com/reearth/reearth-flow/commit/0363d0)

#### 🔧 Bug Fixes

- Mongo persistence leading to duplication of edgeExecution [`c1e11b`](https://github.com/reearth/reearth-flow/commit/c1e11b)
- Mongo persistence is not working for edgeExecution [`f2ad75`](https://github.com/reearth/reearth-flow/commit/f2ad75)
- Implement missing FindEdgeExecution from mockEdgeStorage [`03a12c`](https://github.com/reearth/reearth-flow/commit/03a12c)
- Update edgeExecution on new event instead of duplicate document on mongo [`158840`](https://github.com/reearth/reearth-flow/commit/158840)
- Into to transaction in edge mongo ([#1075](https://github.com/reearth/reearth-flow/pull/1075)) [`30bede`](https://github.com/reearth/reearth-flow/commit/30bede)

#### Miscellaneous Tasks

- Update dependencies for subscriber-2 ([#1483](https://github.com/reearth/reearth-flow/pull/1483)) [`520038`](https://github.com/reearth/reearth-flow/commit/520038)
- Remove edge reference and replace them with node [`cb510f`](https://github.com/reearth/reearth-flow/commit/cb510f)
- Update compositeID on mongo persistence [`527084`](https://github.com/reearth/reearth-flow/commit/527084)
- Dependency upgrade and add missing dependencies ([#1066](https://github.com/reearth/reearth-flow/pull/1066)) [`1d194b`](https://github.com/reearth/reearth-flow/commit/1d194b)
- Aligning the paths in the dockerfile ([#1062](https://github.com/reearth/reearth-flow/pull/1062)) [`3ae558`](https://github.com/reearth/reearth-flow/commit/3ae558)
- Update path in dockerfile ([#1060](https://github.com/reearth/reearth-flow/pull/1060)) [`90cc8b`](https://github.com/reearth/reearth-flow/commit/90cc8b)
- Add HTTP server to subscriber and refactor config ([#934](https://github.com/reearth/reearth-flow/pull/934)) [`1a1d3e`](https://github.com/reearth/reearth-flow/commit/1a1d3e)
- Add main.go to root [`060204`](https://github.com/reearth/reearth-flow/commit/060204)
- Refactor config and use redis url for connection [FLOW-BE-14]  ([#890](https://github.com/reearth/reearth-flow/pull/890)) [`95d241`](https://github.com/reearth/reearth-flow/commit/95d241)

### ui

#### 🚀 Features

- Enhance edge display name with source handle ID ([#1666](https://github.com/reearth/reearth-flow/pull/1666)) [`7b36dd`](https://github.com/reearth/reearth-flow/commit/7b36dd)
- Add support for solid geometry in 3D transformations ([#1659](https://github.com/reearth/reearth-flow/pull/1659)) [`c8e210`](https://github.com/reearth/reearth-flow/commit/c8e210)
- Project vars confirmation dialog on trigger setup [FLOW-FE-276] ([#1629](https://github.com/reearth/reearth-flow/pull/1629)) [`84893d`](https://github.com/reearth/reearth-flow/commit/84893d)
- Added subworkflow create via node&#x2F;edge selection [FLOW-FE-121] ([#1436](https://github.com/reearth/reearth-flow/pull/1436)) [`806f5e`](https://github.com/reearth/reearth-flow/commit/806f5e)
- Added confirmation for debug and deployment runs. ([#1608](https://github.com/reearth/reearth-flow/pull/1608)) [`afaf9c`](https://github.com/reearth/reearth-flow/commit/afaf9c)
- Add attributions dialog [FLOW-FE-289] ([#1583](https://github.com/reearth/reearth-flow/pull/1583)) [`acded1`](https://github.com/reearth/reearth-flow/commit/acded1)
- Decompress intermediate data [FLOW-FE-301] ([#1587](https://github.com/reearth/reearth-flow/pull/1587)) [`9c6b2d`](https://github.com/reearth/reearth-flow/commit/9c6b2d)
- Give user more info around Triggers [FLOW-FE-296] ([#1594](https://github.com/reearth/reearth-flow/pull/1594)) [`d9bcb8`](https://github.com/reearth/reearth-flow/commit/d9bcb8)
- Large Asset Files [FLOW-FE-286] ([#1556](https://github.com/reearth/reearth-flow/pull/1556)) [`1511c1`](https://github.com/reearth/reearth-flow/commit/1511c1)
- Model viewer ([#1563](https://github.com/reearth/reearth-flow/pull/1563)) [`678215`](https://github.com/reearth/reearth-flow/commit/678215)
- Action type filtering in node picker [FLOW-FE-281] ([#1509](https://github.com/reearth/reearth-flow/pull/1509)) [`8430d4`](https://github.com/reearth/reearth-flow/commit/8430d4)
- Disable node prop added [FLOW-FE-270] ([#1480](https://github.com/reearth/reearth-flow/pull/1480)) [`0e4903`](https://github.com/reearth/reearth-flow/commit/0e4903)
- Enhance consolidateOneOfToEnum to handle nested schemas ([#1499](https://github.com/reearth/reearth-flow/pull/1499)) [`2d9cdc`](https://github.com/reearth/reearth-flow/commit/2d9cdc)
- GUI overhaul ([#1498](https://github.com/reearth/reearth-flow/pull/1498)) [`07490b`](https://github.com/reearth/reearth-flow/commit/07490b)
- Implement project copy and import functionality in GraphQL API ([#1469](https://github.com/reearth/reearth-flow/pull/1469)) [`695911`](https://github.com/reearth/reearth-flow/commit/695911)
- GUI improvements ([#1490](https://github.com/reearth/reearth-flow/pull/1490)) [`dd6a87`](https://github.com/reearth/reearth-flow/commit/dd6a87)
- Python code editor ([#1444](https://github.com/reearth/reearth-flow/pull/1444)) [`c40282`](https://github.com/reearth/reearth-flow/commit/c40282)
- Keep cursors in their respective workflows and Hook Refactor [FLOW-FE-267] ([#1418](https://github.com/reearth/reearth-flow/pull/1418)) [`51f20e`](https://github.com/reearth/reearth-flow/commit/51f20e)
- User Facing Logs [FLOW-FE-255] ([#1400](https://github.com/reearth/reearth-flow/pull/1400)) [`6d1fe4`](https://github.com/reearth/reearth-flow/commit/6d1fe4)
- Minor updates 2025-09-12 ([#1428](https://github.com/reearth/reearth-flow/pull/1428)) [`4b614e`](https://github.com/reearth/reearth-flow/commit/4b614e)
- Debug run improvements ([#1422](https://github.com/reearth/reearth-flow/pull/1422)) [`2b62aa`](https://github.com/reearth/reearth-flow/commit/2b62aa)
- Add output path template and corresponding translations [FLOW-FE-256] ([#1415](https://github.com/reearth/reearth-flow/pull/1415)) [`609a19`](https://github.com/reearth/reearth-flow/commit/609a19)
- Detailed feature viewer ([#1411](https://github.com/reearth/reearth-flow/pull/1411)) [`288789`](https://github.com/reearth/reearth-flow/commit/288789)
- Add spotlight user functionality in collaboration components [FLOW-FE-245] ([#1405](https://github.com/reearth/reearth-flow/pull/1405)) [`a3e459`](https://github.com/reearth/reearth-flow/commit/a3e459)
- Move attributions to cleanup UI ([#1403](https://github.com/reearth/reearth-flow/pull/1403)) [`cc8c99`](https://github.com/reearth/reearth-flow/commit/cc8c99)
- Add CityGML data processing and visualization components ([#1402](https://github.com/reearth/reearth-flow/pull/1402)) [`bbd780`](https://github.com/reearth/reearth-flow/commit/bbd780)
- Awareness Part 2 added collaboration popover list [FLOW-FE-245] ([#1401](https://github.com/reearth/reearth-flow/pull/1401)) [`450a66`](https://github.com/reearth/reearth-flow/commit/450a66)
- Intermediate and output data streaming ([#1394](https://github.com/reearth/reearth-flow/pull/1394)) [`32f857`](https://github.com/reearth/reearth-flow/commit/32f857)
- Project var support for workflow import ([#1391](https://github.com/reearth/reearth-flow/pull/1391)) [`15f5df`](https://github.com/reearth/reearth-flow/commit/15f5df)
- Expression Templates ([#1383](https://github.com/reearth/reearth-flow/pull/1383)) [`e46646`](https://github.com/reearth/reearth-flow/commit/e46646)
- Expression Builder ([#1367](https://github.com/reearth/reearth-flow/pull/1367)) [`34cf90`](https://github.com/reearth/reearth-flow/commit/34cf90)
- Enhance button styles and layout in SchemaForm components ([#1326](https://github.com/reearth/reearth-flow/pull/1326)) [`9a3e21`](https://github.com/reearth/reearth-flow/commit/9a3e21)
- CMS UI Dialog [FLOW-FE-226] ([#1300](https://github.com/reearth/reearth-flow/pull/1300)) [`1ea6c2`](https://github.com/reearth/reearth-flow/commit/1ea6c2)
- Add Asset Manager in Dashboard [FLOW-FE-238] ([#1313](https://github.com/reearth/reearth-flow/pull/1313)) [`d3f1a3`](https://github.com/reearth/reearth-flow/commit/d3f1a3)
- Project vars in deployments ([#1295](https://github.com/reearth/reearth-flow/pull/1295)) [`f5f6b7`](https://github.com/reearth/reearth-flow/commit/f5f6b7)
- CMS Integration Mock Server&#x2F;Data [FLOW-FE-226] ([#1292](https://github.com/reearth/reearth-flow/pull/1292)) [`b6f58e`](https://github.com/reearth/reearth-flow/commit/b6f58e)
- Project variables use in params editor [FLOW-FE-181] ([#1282](https://github.com/reearth/reearth-flow/pull/1282)) [`7f226b`](https://github.com/reearth/reearth-flow/commit/7f226b)
- Asset Management System Graphql and Mock Data [FLOW-FE-53] ([#1256](https://github.com/reearth/reearth-flow/pull/1256)) [`f0113f`](https://github.com/reearth/reearth-flow/commit/f0113f)
- Project variable support [FLOW-FE-138] ([#692](https://github.com/reearth/reearth-flow/pull/692)) [`fdc84f`](https://github.com/reearth/reearth-flow/commit/fdc84f)
- Add MSW mock server integration for development [FLOW-BE-163] ([#1237](https://github.com/reearth/reearth-flow/pull/1237)) [`377337`](https://github.com/reearth/reearth-flow/commit/377337)
- Manual save via button or shortcut [FLOW-FE-153] ([#1221](https://github.com/reearth/reearth-flow/pull/1221)) [`92202d`](https://github.com/reearth/reearth-flow/commit/92202d)
- Added maplibre package [FLOW-FE-204] ([#1223](https://github.com/reearth/reearth-flow/pull/1223)) [`ef0f66`](https://github.com/reearth/reearth-flow/commit/ef0f66)
- Node UI overhaul[FLOW-FE-173] ([#1200](https://github.com/reearth/reearth-flow/pull/1200)) [`4dcb66`](https://github.com/reearth/reearth-flow/commit/4dcb66)
- UI overhaul ([#1148](https://github.com/reearth/reearth-flow/pull/1148)) [`3b7a10`](https://github.com/reearth/reearth-flow/commit/3b7a10)
- Improve parameters editor ui ([#1138](https://github.com/reearth/reearth-flow/pull/1138)) [`346ceb`](https://github.com/reearth/reearth-flow/commit/346ceb)
- Full debug run support ([#1107](https://github.com/reearth/reearth-flow/pull/1107)) [`7525f8`](https://github.com/reearth/reearth-flow/commit/7525f8)
- Edge status and intermediate data support ([#1069](https://github.com/reearth/reearth-flow/pull/1069)) [`73cb80`](https://github.com/reearth/reearth-flow/commit/73cb80)
- Added  Versioning GQL Requests ([#962](https://github.com/reearth/reearth-flow/pull/962)) [`638aeb`](https://github.com/reearth/reearth-flow/commit/638aeb)
- Added project duplication and document queries ([#1019](https://github.com/reearth/reearth-flow/pull/1019)) [`28d212`](https://github.com/reearth/reearth-flow/commit/28d212)
- Debug preview ([#1007](https://github.com/reearth/reearth-flow/pull/1007)) [`4d8f25`](https://github.com/reearth/reearth-flow/commit/4d8f25)
- Added customNames for general nodes ([#972](https://github.com/reearth/reearth-flow/pull/972)) [`1095f7`](https://github.com/reearth/reearth-flow/commit/1095f7)
- Enable debug run and show real-time logs ([#975](https://github.com/reearth/reearth-flow/pull/975)) [`a1cabb`](https://github.com/reearth/reearth-flow/commit/a1cabb)
- Subscription set up for real-time logs ([#973](https://github.com/reearth/reearth-flow/pull/973)) [`b6b0e5`](https://github.com/reearth/reearth-flow/commit/b6b0e5)
- Debug run real-time ui ([#961](https://github.com/reearth/reearth-flow/pull/961)) [`d20e02`](https://github.com/reearth/reearth-flow/commit/d20e02)
- Full rebrand support ([#945](https://github.com/reearth/reearth-flow/pull/945)) [`698a48`](https://github.com/reearth/reearth-flow/commit/698a48)
- Share project (workflow canvas) through URL ([#860](https://github.com/reearth/reearth-flow/pull/860)) [`5a0f18`](https://github.com/reearth/reearth-flow/commit/5a0f18)
- Workflow to project importing ([#886](https://github.com/reearth/reearth-flow/pull/886)) [`738c33`](https://github.com/reearth/reearth-flow/commit/738c33)
- Auto layout options (dagre) ([#880](https://github.com/reearth/reearth-flow/pull/880)) [`68ee18`](https://github.com/reearth/reearth-flow/commit/68ee18)
- Import project ([#876](https://github.com/reearth/reearth-flow/pull/876)) [`0b0a12`](https://github.com/reearth/reearth-flow/commit/0b0a12)
- Export project from dashboard ([#862](https://github.com/reearth/reearth-flow/pull/862)) [`dfc93d`](https://github.com/reearth/reearth-flow/commit/dfc93d)
- Preview improvements + moving back to cesium ([#849](https://github.com/reearth/reearth-flow/pull/849)) [`251028`](https://github.com/reearth/reearth-flow/commit/251028)
- Batch Node Customization ([#695](https://github.com/reearth/reearth-flow/pull/695)) [`bbee30`](https://github.com/reearth/reearth-flow/commit/bbee30)
- Basic project version history panel component ([#822](https://github.com/reearth/reearth-flow/pull/822)) [`1829c4`](https://github.com/reearth/reearth-flow/commit/1829c4)
- Yaml file deployment support ([#808](https://github.com/reearth/reearth-flow/pull/808)) [`58eab6`](https://github.com/reearth/reearth-flow/commit/58eab6)
- Added subflow creation on multi select. ([#756](https://github.com/reearth/reearth-flow/pull/756)) [`e3c440`](https://github.com/reearth/reearth-flow/commit/e3c440)
- Trigger list &amp; details &amp; CRUD ([#770](https://github.com/reearth/reearth-flow/pull/770)) [`83c0aa`](https://github.com/reearth/reearth-flow/commit/83c0aa)
- Add graphql trigger CRUD to lib ([#777](https://github.com/reearth/reearth-flow/pull/777)) [`9bd329`](https://github.com/reearth/reearth-flow/commit/9bd329)
- Improvements to dashboard ui ([#771](https://github.com/reearth/reearth-flow/pull/771)) [`24556d`](https://github.com/reearth/reearth-flow/commit/24556d)
- Make deployment files updatable ([#769](https://github.com/reearth/reearth-flow/pull/769)) [`9b733e`](https://github.com/reearth/reearth-flow/commit/9b733e)
- Improve dashboard and jobs manager ([#765](https://github.com/reearth/reearth-flow/pull/765)) [`0ef532`](https://github.com/reearth/reearth-flow/commit/0ef532)
- Create deployment from file ([#752](https://github.com/reearth/reearth-flow/pull/752)) [`282323`](https://github.com/reearth/reearth-flow/commit/282323)
- Hide reader&#x2F;writer for toolbox on subworkflows ([#745](https://github.com/reearth/reearth-flow/pull/745)) [`858e81`](https://github.com/reearth/reearth-flow/commit/858e81)
- Hook up jobs and add loading status to run details ([#721](https://github.com/reearth/reearth-flow/pull/721)) [`1e4dd5`](https://github.com/reearth/reearth-flow/commit/1e4dd5)
- Subworkflow compatibility with worker ([#683](https://github.com/reearth/reearth-flow/pull/683)) [`7daf53`](https://github.com/reearth/reearth-flow/commit/7daf53)
- Hook up params editor ([#677](https://github.com/reearth/reearth-flow/pull/677)) [`7c535a`](https://github.com/reearth/reearth-flow/commit/7c535a)
- Add select lang to AccountUpdateDialog ([#671](https://github.com/reearth/reearth-flow/pull/671)) [`7c6d1e`](https://github.com/reearth/reearth-flow/commit/7c6d1e)
- Subworkflow rename ([#595](https://github.com/reearth/reearth-flow/pull/595)) [`5cf379`](https://github.com/reearth/reearth-flow/commit/5cf379)
- Move subworkflow add button ([#634](https://github.com/reearth/reearth-flow/pull/634)) [`067043`](https://github.com/reearth/reearth-flow/commit/067043)
- Use maplibre instead of cesium for 2d preview ([#616](https://github.com/reearth/reearth-flow/pull/616)) [`fb5d5f`](https://github.com/reearth/reearth-flow/commit/fb5d5f)
- Improve deployment manager ([#610](https://github.com/reearth/reearth-flow/pull/610)) [`2b1398`](https://github.com/reearth/reearth-flow/commit/2b1398)
- Update deployment support ([#605](https://github.com/reearth/reearth-flow/pull/605)) [`b54eb8`](https://github.com/reearth/reearth-flow/commit/b54eb8)
- Deployments manager + UI improvements ([#600](https://github.com/reearth/reearth-flow/pull/600)) [`acea37`](https://github.com/reearth/reearth-flow/commit/acea37)
- Actions Panel Params Fixes ([#598](https://github.com/reearth/reearth-flow/pull/598)) [`087fce`](https://github.com/reearth/reearth-flow/commit/087fce)
- Right Panel Action Parameters ([#564](https://github.com/reearth/reearth-flow/pull/564)) [`1a4465`](https://github.com/reearth/reearth-flow/commit/1a4465)
- Schema Form - RSJF Integration (for action parameters) ([#524](https://github.com/reearth/reearth-flow/pull/524)) [`4cdd78`](https://github.com/reearth/reearth-flow/commit/4cdd78)
- Copy and paste functionality for nodes and edges ([#481](https://github.com/reearth/reearth-flow/pull/481)) [`85997f`](https://github.com/reearth/reearth-flow/commit/85997f)
- Undo &amp; redo canvas actions ([#477](https://github.com/reearth/reearth-flow/pull/477)) [`fc795c`](https://github.com/reearth/reearth-flow/commit/fc795c)
- Improve runs manager UI and UX ([#451](https://github.com/reearth/reearth-flow/pull/451)) [`e41af5`](https://github.com/reearth/reearth-flow/commit/e41af5)
- Finalize tailwind changes ([#448](https://github.com/reearth/reearth-flow/pull/448)) [`21068d`](https://github.com/reearth/reearth-flow/commit/21068d)
- Basic shortcut support ([#438](https://github.com/reearth/reearth-flow/pull/438)) [`97eec7`](https://github.com/reearth/reearth-flow/commit/97eec7)
- Deploy project ui&#x2F;ux ([#433](https://github.com/reearth/reearth-flow/pull/433)) [`ea2af6`](https://github.com/reearth/reearth-flow/commit/ea2af6)
- Project Pagination ([#414](https://github.com/reearth/reearth-flow/pull/414)) [`3bd7e9`](https://github.com/reearth/reearth-flow/commit/3bd7e9)
- Update node creation to use actual actions ([#411](https://github.com/reearth/reearth-flow/pull/411)) [`398bbf`](https://github.com/reearth/reearth-flow/commit/398bbf)
- Basic notification system ([#405](https://github.com/reearth/reearth-flow/pull/405)) [`54f583`](https://github.com/reearth/reearth-flow/commit/54f583)
- Warning dialog for project and workspace deletion ([#404](https://github.com/reearth/reearth-flow/pull/404)) [`7b0658`](https://github.com/reearth/reearth-flow/commit/7b0658)
- Update password ([#387](https://github.com/reearth/reearth-flow/pull/387)) [`6e2cdd`](https://github.com/reearth/reearth-flow/commit/6e2cdd)
- Actions list ([#362](https://github.com/reearth/reearth-flow/pull/362)) [`b5b7b0`](https://github.com/reearth/reearth-flow/commit/b5b7b0)
- Additional functionality for sub workflows ([#377](https://github.com/reearth/reearth-flow/pull/377)) [`21fc17`](https://github.com/reearth/reearth-flow/commit/21fc17)
- Update Me Implementation ([#381](https://github.com/reearth/reearth-flow/pull/381)) [`a07101`](https://github.com/reearth/reearth-flow/commit/a07101)
- Yjs setup for collaborative editing ([#344](https://github.com/reearth/reearth-flow/pull/344)) [`eacb6d`](https://github.com/reearth/reearth-flow/commit/eacb6d)
- Setup testing environment and add some basic tests ([#347](https://github.com/reearth/reearth-flow/pull/347)) [`dd53d9`](https://github.com/reearth/reearth-flow/commit/dd53d9)
- Logs UI ([#330](https://github.com/reearth/reearth-flow/pull/330)) [`4a619b`](https://github.com/reearth/reearth-flow/commit/4a619b)
- Edit Project ([#321](https://github.com/reearth/reearth-flow/pull/321)) [`806e17`](https://github.com/reearth/reearth-flow/commit/806e17)
- Workspace CRUD ([#261](https://github.com/reearth/reearth-flow/pull/261)) [`dcefd7`](https://github.com/reearth/reearth-flow/commit/dcefd7)
- Improve node functionality + perf improves + bug fixes ([#282](https://github.com/reearth/reearth-flow/pull/282)) [`e8c434`](https://github.com/reearth/reearth-flow/commit/e8c434)
- Route Param Validation and Others ([#240](https://github.com/reearth/reearth-flow/pull/240)) [`6cc203`](https://github.com/reearth/reearth-flow/commit/6cc203)
- Project API integration ([#227](https://github.com/reearth/reearth-flow/pull/227)) [`eda7cb`](https://github.com/reearth/reearth-flow/commit/eda7cb)
- Sub workflow UI ([#236](https://github.com/reearth/reearth-flow/pull/236)) [`aac5ac`](https://github.com/reearth/reearth-flow/commit/aac5ac)
- User query refactored ([#237](https://github.com/reearth/reearth-flow/pull/237)) [`82b371`](https://github.com/reearth/reearth-flow/commit/82b371)
- Workspace API Integration  ([#222](https://github.com/reearth/reearth-flow/pull/222)) [`022fe1`](https://github.com/reearth/reearth-flow/commit/022fe1)
- Workspace settings pages ([#223](https://github.com/reearth/reearth-flow/pull/223)) [`bb6ea6`](https://github.com/reearth/reearth-flow/commit/bb6ea6)
- GraphQL Integration ([#217](https://github.com/reearth/reearth-flow/pull/217)) [`2d34a7`](https://github.com/reearth/reearth-flow/commit/2d34a7)
- Setup for management freatures ([#200](https://github.com/reearth/reearth-flow/pull/200)) [`c8cd16`](https://github.com/reearth/reearth-flow/commit/c8cd16)
- Auth0 Integration ([#207](https://github.com/reearth/reearth-flow/pull/207)) [`d608e3`](https://github.com/reearth/reearth-flow/commit/d608e3)
- Maximize view from Bottom Panel ([#199](https://github.com/reearth/reearth-flow/pull/199)) [`a0cc1c`](https://github.com/reearth/reearth-flow/commit/a0cc1c)
- Improve UI and refactor canvas ([#197](https://github.com/reearth/reearth-flow/pull/197)) [`d7cf10`](https://github.com/reearth/reearth-flow/commit/d7cf10)
- Reearth Core  ([#196](https://github.com/reearth/reearth-flow/pull/196)) [`89f41c`](https://github.com/reearth/reearth-flow/commit/89f41c)
- Table Component ([#161](https://github.com/reearth/reearth-flow/pull/161)) [`3e6954`](https://github.com/reearth/reearth-flow/commit/3e6954)
- Update dashboard and editor ui ([#194](https://github.com/reearth/reearth-flow/pull/194)) [`c7ee4f`](https://github.com/reearth/reearth-flow/commit/c7ee4f)
- Params editor ([#188](https://github.com/reearth/reearth-flow/pull/188)) [`3bedde`](https://github.com/reearth/reearth-flow/commit/3bedde)
- Add tanstack query support ([#182](https://github.com/reearth/reearth-flow/pull/182)) [`816ede`](https://github.com/reearth/reearth-flow/commit/816ede)
- Routing + wip dashboard ([#167](https://github.com/reearth/reearth-flow/pull/167)) [`876ff7`](https://github.com/reearth/reearth-flow/commit/876ff7)
- Design prototyping 5 ([#166](https://github.com/reearth/reearth-flow/pull/166)) [`40be41`](https://github.com/reearth/reearth-flow/commit/40be41)
- Design prototyping ([#139](https://github.com/reearth/reearth-flow/pull/139)) [`489306`](https://github.com/reearth/reearth-flow/commit/489306)
- Design prototyping + extras ([#131](https://github.com/reearth/reearth-flow/pull/131)) [`9d88cc`](https://github.com/reearth/reearth-flow/commit/9d88cc)
- Ui&#x2F;ux improvements ([#124](https://github.com/reearth/reearth-flow/pull/124)) [`8fdf55`](https://github.com/reearth/reearth-flow/commit/8fdf55)
- Basic ui structure ([#88](https://github.com/reearth/reearth-flow/pull/88)) [`210552`](https://github.com/reearth/reearth-flow/commit/210552)

#### 🔧 Bug Fixes

- Declare global ydoc interface and assign yDoc to window object for debugging [FLOW-FE-324] ([#1676](https://github.com/reearth/reearth-flow/pull/1676)) [`aa2833`](https://github.com/reearth/reearth-flow/commit/aa2833)
- Adjust node intersection check to use correct drop position [FLOW-FE-323] ([#1670](https://github.com/reearth/reearth-flow/pull/1670)) [`89bb1e`](https://github.com/reearth/reearth-flow/commit/89bb1e)
- Edge display name in data preview [`46902d`](https://github.com/reearth/reearth-flow/commit/46902d)
- Generate unique edge IDs when adding edges in useNodes ([#1650](https://github.com/reearth/reearth-flow/pull/1650)) [`f6ca97`](https://github.com/reearth/reearth-flow/commit/f6ca97)
- Temp disable action disabling shortcut and context menu ([#1649](https://github.com/reearth/reearth-flow/pull/1649)) [`02a65f`](https://github.com/reearth/reearth-flow/commit/02a65f)
- Hide workflow variables dialog on triggers ([#1648](https://github.com/reearth/reearth-flow/pull/1648)) [`6a1645`](https://github.com/reearth/reearth-flow/commit/6a1645)
- Changed project variables to workflow variables (user facing) [FLOW-FE-313] ([#1646](https://github.com/reearth/reearth-flow/pull/1646)) [`bf909a`](https://github.com/reearth/reearth-flow/commit/bf909a)
- Update formatCellValue to handle false, undefined and null values correctly ([#1645](https://github.com/reearth/reearth-flow/pull/1645)) [`848c2d`](https://github.com/reearth/reearth-flow/commit/848c2d)
- Tabular Viewer Properties -&gt; Attributes [FLOW-FE-314] ([#1644](https://github.com/reearth/reearth-flow/pull/1644)) [`44d0bd`](https://github.com/reearth/reearth-flow/commit/44d0bd)
- Change from node&#x2F;nodes to action&#x2F;actions for translations [FLOW-FE-312] ([#1640](https://github.com/reearth/reearth-flow/pull/1640)) [`133a4a`](https://github.com/reearth/reearth-flow/commit/133a4a)
- Debug and Deployment Dialogs Switch to Popovers [FLOW-FE-310] ([#1633](https://github.com/reearth/reearth-flow/pull/1633)) [`75d9ad`](https://github.com/reearth/reearth-flow/commit/75d9ad)
- Updated version canvas to match shared and regular canvas [FLOW-FE-309] ([#1623](https://github.com/reearth/reearth-flow/pull/1623)) [`8036c6`](https://github.com/reearth/reearth-flow/commit/8036c6)
- Various Small UI Bug Fixes and Improvements [FLOW-FE-291] ([#1578](https://github.com/reearth/reearth-flow/pull/1578)) [`e2ea94`](https://github.com/reearth/reearth-flow/commit/e2ea94)
- Removed duplicate updateMe mutation ([#1627](https://github.com/reearth/reearth-flow/pull/1627)) [`5e25d5`](https://github.com/reearth/reearth-flow/commit/5e25d5)
- Values in the value editor get lost [FLOW-FE-307] ([#1618](https://github.com/reearth/reearth-flow/pull/1618)) [`97ae18`](https://github.com/reearth/reearth-flow/commit/97ae18)
- Keyword Search: Projects, Deployments, Triggers, Jobs [FLOW-FE-224] ([#1595](https://github.com/reearth/reearth-flow/pull/1595)) [`0dddff`](https://github.com/reearth/reearth-flow/commit/0dddff)
- Add onNodesDeleteCleanup to handle edge deletion on node removal [FLOW-FE-292] ([#1581](https://github.com/reearth/reearth-flow/pull/1581)) [`686e6a`](https://github.com/reearth/reearth-flow/commit/686e6a)
- Job Details OutputURLs are now refetched correctly [FLOW-FE-208] ([#1571](https://github.com/reearth/reearth-flow/pull/1571)) [`e150bd`](https://github.com/reearth/reearth-flow/commit/e150bd)
- Remove unnecessary message cleaning logic in LogsConsole [FLOW-FE-288] ([#1567](https://github.com/reearth/reearth-flow/pull/1567)) [`601e80`](https://github.com/reearth/reearth-flow/commit/601e80)
- Subworkflow input and output router fix [FLOW-FE-280] ([#1491](https://github.com/reearth/reearth-flow/pull/1491)) [`329e54`](https://github.com/reearth/reearth-flow/commit/329e54)
- CMS assetId cleanup before querying useGetCMSAsset ([#1566](https://github.com/reearth/reearth-flow/pull/1566)) [`dcb4fc`](https://github.com/reearth/reearth-flow/commit/dcb4fc)
- Prevent shared canvas users from appearing in regular canvas [FLOW-FE-283] ([#1558](https://github.com/reearth/reearth-flow/pull/1558)) [`29be2e`](https://github.com/reearth/reearth-flow/commit/29be2e)
- Port names being overridden by property value [FLOW-FE-279] ([#1547](https://github.com/reearth/reearth-flow/pull/1547)) [`8e218d`](https://github.com/reearth/reearth-flow/commit/8e218d)
- Version Dialog Fix and Share Canvas Updates ([#1533](https://github.com/reearth/reearth-flow/pull/1533)) [`6096c5`](https://github.com/reearth/reearth-flow/commit/6096c5)
- Added userFacingLogsUrl for job ([#1511](https://github.com/reearth/reearth-flow/pull/1511)) [`f2d066`](https://github.com/reearth/reearth-flow/commit/f2d066)
- Preserve title for patched anyOf items for UI ([#1518](https://github.com/reearth/reearth-flow/pull/1518)) [`a1bc3a`](https://github.com/reearth/reearth-flow/commit/a1bc3a)
- Fix layout structure in FieldTemplate and TitleFieldTemplate [FLOW-FE-282] ([#1508](https://github.com/reearth/reearth-flow/pull/1508)) [`1c9665`](https://github.com/reearth/reearth-flow/commit/1c9665)
- Remove file or folder option for param editor ([#1510](https://github.com/reearth/reearth-flow/pull/1510)) [`e07cb0`](https://github.com/reearth/reearth-flow/commit/e07cb0)
- Mid Alpha Assessment Small Fixes [FLOW-FE-271, FLOW-FE-272, FLOW-FE-273, FLOW-FE-277] ([#1459](https://github.com/reearth/reearth-flow/pull/1459)) [`ff9cb3`](https://github.com/reearth/reearth-flow/commit/ff9cb3)
- Node Picker Hot Keys Added [FLOW-FE-266] ([#1473](https://github.com/reearth/reearth-flow/pull/1473)) [`52db26`](https://github.com/reearth/reearth-flow/commit/52db26)
- Add Default Values on Node Creation [FLOW-FE-269] ([#1472](https://github.com/reearth/reearth-flow/pull/1472)) [`d07d15`](https://github.com/reearth/reearth-flow/commit/d07d15)
- Collapsible Node Handles and Color Input Fix [FLOW-FE-252] ([#1395](https://github.com/reearth/reearth-flow/pull/1395)) [`1b9dda`](https://github.com/reearth/reearth-flow/commit/1b9dda)
- Added Multipolygon and Multiline support  ([#1439](https://github.com/reearth/reearth-flow/pull/1439)) [`175338`](https://github.com/reearth/reearth-flow/commit/175338)
- Minor fixes and improvements ([#1437](https://github.com/reearth/reearth-flow/pull/1437)) [`9d03e4`](https://github.com/reearth/reearth-flow/commit/9d03e4)
- Added nodeName to logs and removed metadata ([#1431](https://github.com/reearth/reearth-flow/pull/1431)) [`167f37`](https://github.com/reearth/reearth-flow/commit/167f37)
- Prevent default for reader, transformers and writer dialog ([#1414](https://github.com/reearth/reearth-flow/pull/1414)) [`69a2e4`](https://github.com/reearth/reearth-flow/commit/69a2e4)
- Re-enable handleNodeDragStop for Batch Nodes ([#1407](https://github.com/reearth/reearth-flow/pull/1407)) [`b565a0`](https://github.com/reearth/reearth-flow/commit/b565a0)
- Awarness init and test ([#1373](https://github.com/reearth/reearth-flow/pull/1373)) [`be1cf9`](https://github.com/reearth/reearth-flow/commit/be1cf9)
- Added point selection halo [FLOW-FE-236] ([#1349](https://github.com/reearth/reearth-flow/pull/1349)) [`9cf706`](https://github.com/reearth/reearth-flow/commit/9cf706)
- Keyboard shortcuts [FLOW-FE-241] ([#1393](https://github.com/reearth/reearth-flow/pull/1393)) [`3fbb98`](https://github.com/reearth/reearth-flow/commit/3fbb98)
- Added react-query for debug run data caching [FLOW-FE-247] ([#1360](https://github.com/reearth/reearth-flow/pull/1360)) [`880018`](https://github.com/reearth/reearth-flow/commit/880018)
- Disable keyboard shortcuts ([#1388](https://github.com/reearth/reearth-flow/pull/1388)) [`ffaf90`](https://github.com/reearth/reearth-flow/commit/ffaf90)
- Ensure oneOf from definitions has a dropdown menu [FLOW-FE-250] ([#1364](https://github.com/reearth/reearth-flow/pull/1364)) [`48a347`](https://github.com/reearth/reearth-flow/commit/48a347)
- Prevent clustering on polygons and lines ([#1380](https://github.com/reearth/reearth-flow/pull/1380)) [`960bda`](https://github.com/reearth/reearth-flow/commit/960bda)
- Saving Project, Deleting Asset and Debounced Search Fix [FLOW-FE-246] ([#1334](https://github.com/reearth/reearth-flow/pull/1334)) [`9fa4f1`](https://github.com/reearth/reearth-flow/commit/9fa4f1)
- Allow node params and customizations to save at same time [FLOW-FE-248] ([#1356](https://github.com/reearth/reearth-flow/pull/1356)) [`b8a60e`](https://github.com/reearth/reearth-flow/commit/b8a60e)
- Tabular View Search, faster scroll, jump to [FLOW-FE-237] ([#1316](https://github.com/reearth/reearth-flow/pull/1316)) [`d3ef3b`](https://github.com/reearth/reearth-flow/commit/d3ef3b)
- Refactor combined debug panel (Logs and Data Viewer) [FLOW-FE-209] ([#1269](https://github.com/reearth/reearth-flow/pull/1269)) [`dac68a`](https://github.com/reearth/reearth-flow/commit/dac68a)
- GetJob Debug Run Infinite Loop Fix [FLOW-FE-172] ([#1266](https://github.com/reearth/reearth-flow/pull/1266)) [`44dc69`](https://github.com/reearth/reearth-flow/commit/44dc69)
- Reviewed Toasts, API fallbacks,  Reusable RenderFallback Component [FLOW-FE-220] ([#1250](https://github.com/reearth/reearth-flow/pull/1250)) [`4c4e07`](https://github.com/reearth/reearth-flow/commit/4c4e07)
- DevMode and mockEnabled env vars ([#1257](https://github.com/reearth/reearth-flow/pull/1257)) [`c3b915`](https://github.com/reearth/reearth-flow/commit/c3b915)
- Refactor for geojson components [FLOW-FE-186] ([#1251](https://github.com/reearth/reearth-flow/pull/1251)) [`34aa12`](https://github.com/reearth/reearth-flow/commit/34aa12)
- Added a generic error page for general errors [FLOW-FE-212] ([#1241](https://github.com/reearth/reearth-flow/pull/1241)) [`722d2b`](https://github.com/reearth/reearth-flow/commit/722d2b)
- Map Libre Improvements for All Geometry types [FLOW-FE-213] ([#1240](https://github.com/reearth/reearth-flow/pull/1240)) [`871f7b`](https://github.com/reearth/reearth-flow/commit/871f7b)
- Added support for triangle and rectangle ([#1238](https://github.com/reearth/reearth-flow/pull/1238)) [`0f3651`](https://github.com/reearth/reearth-flow/commit/0f3651)
- Added error handling for corrupted project [FLOW-FE-164] ([#1217](https://github.com/reearth/reearth-flow/pull/1217)) [`718da4`](https://github.com/reearth/reearth-flow/commit/718da4)
- Added condition to check whether confirmaiton dialog is open or not ([#1213](https://github.com/reearth/reearth-flow/pull/1213)) [`c2fae1`](https://github.com/reearth/reearth-flow/commit/c2fae1)
- Versioning with live previewing [FLOW-FE-152] ([#1190](https://github.com/reearth/reearth-flow/pull/1190)) [`3d9d75`](https://github.com/reearth/reearth-flow/commit/3d9d75)
- Added virtualizer for data table [FLOW-FE-180] ([#1210](https://github.com/reearth/reearth-flow/pull/1210)) [`cd3fcf`](https://github.com/reearth/reearth-flow/commit/cd3fcf)
- Import via Shared Url to Workspaces [FLOW-FE-175]  ([#1208](https://github.com/reearth/reearth-flow/pull/1208)) [`bcd23f`](https://github.com/reearth/reearth-flow/commit/bcd23f)
- Read only and onClose params fix for Shared Canvas [FLOW-FE-176] ([#1206](https://github.com/reearth/reearth-flow/pull/1206)) [`20a8c5`](https://github.com/reearth/reearth-flow/commit/20a8c5)
- Share Dialog to a Popover [FLOW-FE-160] ([#1186](https://github.com/reearth/reearth-flow/pull/1186)) [`efddb4`](https://github.com/reearth/reearth-flow/commit/efddb4)
- Deletion dialog for input and output routers [FLOW-FE-90] ([#1169](https://github.com/reearth/reearth-flow/pull/1169)) [`84e8c4`](https://github.com/reearth/reearth-flow/commit/84e8c4)
- Prevent deletion in shared canvas ([#1204](https://github.com/reearth/reearth-flow/pull/1204)) [`416e0a`](https://github.com/reearth/reearth-flow/commit/416e0a)
- Node Double Click Same Across Nodes [FLOW-FE-170] ([#1201](https://github.com/reearth/reearth-flow/pull/1201)) [`7c582d`](https://github.com/reearth/reearth-flow/commit/7c582d)
- Removed redundant logic from combinedFilter function ([#1197](https://github.com/reearth/reearth-flow/pull/1197)) [`abd06d`](https://github.com/reearth/reearth-flow/commit/abd06d)
- Removed console.log and set edges to deselect on paste [FLOW-FE-167] ([#1191](https://github.com/reearth/reearth-flow/pull/1191)) [`e81bce`](https://github.com/reearth/reearth-flow/commit/e81bce)
- Canvas Context Menu Refactor [FLOW-FE-166] ([#1183](https://github.com/reearth/reearth-flow/pull/1183)) [`19fdce`](https://github.com/reearth/reearth-flow/commit/19fdce)
- Workflow tab name update ([#1166](https://github.com/reearth/reearth-flow/pull/1166)) [`82c6cd`](https://github.com/reearth/reearth-flow/commit/82c6cd)
- Toast added for yjs doc missing for rollback ([#1164](https://github.com/reearth/reearth-flow/pull/1164)) [`945f49`](https://github.com/reearth/reearth-flow/commit/945f49)
- Cut added [FLOW-FE-110] ([#1151](https://github.com/reearth/reearth-flow/pull/1151)) [`201e8b`](https://github.com/reearth/reearth-flow/commit/201e8b)
- Subworkflow customizations added ([#1161](https://github.com/reearth/reearth-flow/pull/1161)) [`82fb62`](https://github.com/reearth/reearth-flow/commit/82fb62)
- Added mouse position for paste [FLOW-FE-158] ([#1147](https://github.com/reearth/reearth-flow/pull/1147)) [`1e9ed8`](https://github.com/reearth/reearth-flow/commit/1e9ed8)
- Refresh copy after five mins [FLOW-FE-156] ([#1146](https://github.com/reearth/reearth-flow/pull/1146)) [`cae718`](https://github.com/reearth/reearth-flow/commit/cae718)
- Copy and paste cross project refactor [FLOW-FE-96] ([#1136](https://github.com/reearth/reearth-flow/pull/1136)) [`da8284`](https://github.com/reearth/reearth-flow/commit/da8284)
- Added selection context menu and deletion ([#1127](https://github.com/reearth/reearth-flow/pull/1127)) [`fc288b`](https://github.com/reearth/reearth-flow/commit/fc288b)
- Docker file postcss removal ([#1126](https://github.com/reearth/reearth-flow/pull/1126)) [`acec29`](https://github.com/reearth/reearth-flow/commit/acec29)
- Context menu and node pickers added for canvas [FLOW-FE-140] ([#1041](https://github.com/reearth/reearth-flow/pull/1041)) [`491e6d`](https://github.com/reearth/reearth-flow/commit/491e6d)
- Removed conditional logic for edge remove ([#1094](https://github.com/reearth/reearth-flow/pull/1094)) [`9de077`](https://github.com/reearth/reearth-flow/commit/9de077)
- Remove trailing comma from reearth_config.json.template [`625a6d`](https://github.com/reearth/reearth-flow/commit/625a6d)
- Name and description editable on project duplication ([#1072](https://github.com/reearth/reearth-flow/pull/1072)) [`ca7c37`](https://github.com/reearth/reearth-flow/commit/ca7c37)
- Removed tempYDoc ([#1074](https://github.com/reearth/reearth-flow/pull/1074)) [`090891`](https://github.com/reearth/reearth-flow/commit/090891)
- Wrapped SharedCanvas component with EditorProvider ([#1022](https://github.com/reearth/reearth-flow/pull/1022)) [`944006`](https://github.com/reearth/reearth-flow/commit/944006)
- Added subscription for jobs ([#842](https://github.com/reearth/reearth-flow/pull/842)) [`d63e3a`](https://github.com/reearth/reearth-flow/commit/d63e3a)
- New project ydoc init and improvement ([#1020](https://github.com/reearth/reearth-flow/pull/1020)) [`9e524d`](https://github.com/reearth/reearth-flow/commit/9e524d)
- Improve project import synchronization and error handling ([#995](https://github.com/reearth/reearth-flow/pull/995)) [`718dae`](https://github.com/reearth/reearth-flow/commit/718dae)
- Websocket setup for editor, project import&#x2F;export and workflow import ([#963](https://github.com/reearth/reearth-flow/pull/963)) [`d07dfd`](https://github.com/reearth/reearth-flow/commit/d07dfd)
- Copy&#x2F;pasting subworkflows, subworkflowId prop, workflow removal ([#948](https://github.com/reearth/reearth-flow/pull/948)) [`d38a8f`](https://github.com/reearth/reearth-flow/commit/d38a8f)
- Removed readers from ActionList if present in canvas ([#953](https://github.com/reearth/reearth-flow/pull/953)) [`f2b9dc`](https://github.com/reearth/reearth-flow/commit/f2b9dc)
- RJSF nested anyOf patch ([#949](https://github.com/reearth/reearth-flow/pull/949)) [`bcb897`](https://github.com/reearth/reearth-flow/commit/bcb897)
- Added reset button for colours. ([#951](https://github.com/reearth/reearth-flow/pull/951)) [`05ea53`](https://github.com/reearth/reearth-flow/commit/05ea53)
- Job Details Update ([#902](https://github.com/reearth/reearth-flow/pull/902)) [`999866`](https://github.com/reearth/reearth-flow/commit/999866)
- Added correct colours, removed resources shortcut ([#928](https://github.com/reearth/reearth-flow/pull/928)) [`f1ac89`](https://github.com/reearth/reearth-flow/commit/f1ac89)
- Project Duplication ([#925](https://github.com/reearth/reearth-flow/pull/925)) [`9e387e`](https://github.com/reearth/reearth-flow/commit/9e387e)
- Change Dialog added to version history ([#922](https://github.com/reearth/reearth-flow/pull/922)) [`a8d35c`](https://github.com/reearth/reearth-flow/commit/a8d35c)
- Added simple search for members ([#923](https://github.com/reearth/reearth-flow/pull/923)) [`2149e3`](https://github.com/reearth/reearth-flow/commit/2149e3)
- Added dialog for adding members to a team workspace ([#894](https://github.com/reearth/reearth-flow/pull/894)) [`4a6470`](https://github.com/reearth/reearth-flow/commit/4a6470)
- Text Area and Input Fix for Params ([#891](https://github.com/reearth/reearth-flow/pull/891)) [`5be448`](https://github.com/reearth/reearth-flow/commit/5be448)
- Subworkflow port name updating ([#889](https://github.com/reearth/reearth-flow/pull/889)) [`b81f66`](https://github.com/reearth/reearth-flow/commit/b81f66)
- Added params on click useYNodes node change ([#882](https://github.com/reearth/reearth-flow/pull/882)) [`2f0c37`](https://github.com/reearth/reearth-flow/commit/2f0c37)
- Improved Canvas Nav V-2 ([#871](https://github.com/reearth/reearth-flow/pull/871)) [`74b334`](https://github.com/reearth/reearth-flow/commit/74b334)
- Changes to node selection and  sample edge animations ([#856](https://github.com/reearth/reearth-flow/pull/856)) [`982085`](https://github.com/reearth/reearth-flow/commit/982085)
- Added temp fix for note text ([#877](https://github.com/reearth/reearth-flow/pull/877)) [`c3d338`](https://github.com/reearth/reearth-flow/commit/c3d338)
- Editor UI fixes ([#878](https://github.com/reearth/reearth-flow/pull/878)) [`b3230d`](https://github.com/reearth/reearth-flow/commit/b3230d)
- Customization for note node ([#863](https://github.com/reearth/reearth-flow/pull/863)) [`be04ef`](https://github.com/reearth/reearth-flow/commit/be04ef)
- Routing back to all jobs and status icon fix. ([#846](https://github.com/reearth/reearth-flow/pull/846)) [`e044f7`](https://github.com/reearth/reearth-flow/commit/e044f7)
- Cleanup for parentworkflow edges on sub selection creation ([#843](https://github.com/reearth/reearth-flow/pull/843)) [`9a54b8`](https://github.com/reearth/reearth-flow/commit/9a54b8)
- Added screenToFlowPosition for nodepickerdialog ([#835](https://github.com/reearth/reearth-flow/pull/835)) [`2c1e9e`](https://github.com/reearth/reearth-flow/commit/2c1e9e)
- Sorting added for projects and jobs ([#830](https://github.com/reearth/reearth-flow/pull/830)) [`7107ba`](https://github.com/reearth/reearth-flow/commit/7107ba)
- Batch nodes ([#837](https://github.com/reearth/reearth-flow/pull/837)) [`4d8613`](https://github.com/reearth/reearth-flow/commit/4d8613)
- GraphQL fix for projects ([#824](https://github.com/reearth/reearth-flow/pull/824)) [`c09a86`](https://github.com/reearth/reearth-flow/commit/c09a86)
- Subworkflow router node deletion ([#812](https://github.com/reearth/reearth-flow/pull/812)) [`2a0f6f`](https://github.com/reearth/reearth-flow/commit/2a0f6f)
- Added mock data and new log type ([#784](https://github.com/reearth/reearth-flow/pull/784)) [`97b11f`](https://github.com/reearth/reearth-flow/commit/97b11f)
- Pulled out routers await of the undoTrackerActionWrapper ([#807](https://github.com/reearth/reearth-flow/pull/807)) [`c69d7d`](https://github.com/reearth/reearth-flow/commit/c69d7d)
- Collaborative editing ([#789](https://github.com/reearth/reearth-flow/pull/789)) [`dd6e95`](https://github.com/reearth/reearth-flow/commit/dd6e95)
- Conditional rendering for details and required descs ([#796](https://github.com/reearth/reearth-flow/pull/796)) [`16a6eb`](https://github.com/reearth/reearth-flow/commit/16a6eb)
- Trigger Descriptions added ([#792](https://github.com/reearth/reearth-flow/pull/792)) [`465120`](https://github.com/reearth/reearth-flow/commit/465120)
- Added warning toasts and details fix ([#782](https://github.com/reearth/reearth-flow/pull/782)) [`3600b6`](https://github.com/reearth/reearth-flow/commit/3600b6)
- BASE_URL moved into useFetch ([#785](https://github.com/reearth/reearth-flow/pull/785)) [`c5f2c5`](https://github.com/reearth/reearth-flow/commit/c5f2c5)
- Removed reader add if more than one ([#766](https://github.com/reearth/reearth-flow/pull/766)) [`f17937`](https://github.com/reearth/reearth-flow/commit/f17937)
- Don&[#39](https://github.com/reearth/reearth-flow/pull/39);t allow whitespace in deployment custom name [`df5ff3`](https://github.com/reearth/reearth-flow/commit/df5ff3)
- Input&#x2F;output router filtering for main workflow ([#746](https://github.com/reearth/reearth-flow/pull/746)) [`8229a4`](https://github.com/reearth/reearth-flow/commit/8229a4)
- SubWork Flow Multi Select Deletion ([#743](https://github.com/reearth/reearth-flow/pull/743)) [`c71185`](https://github.com/reearth/reearth-flow/commit/c71185)
- Some broken ui ([#748](https://github.com/reearth/reearth-flow/pull/748)) [`31b8aa`](https://github.com/reearth/reearth-flow/commit/31b8aa)
- Other languages add for actions, small border fix &amp; remove nav arrows ([#731](https://github.com/reearth/reearth-flow/pull/731)) [`675cd6`](https://github.com/reearth/reearth-flow/commit/675cd6)
- EntrygraphId and subgraph entry id should be same ([#726](https://github.com/reearth/reearth-flow/pull/726)) [`8014d3`](https://github.com/reearth/reearth-flow/commit/8014d3)
- Node conversion [`a46490`](https://github.com/reearth/reearth-flow/commit/a46490)
- Conversion of workflows ([#725](https://github.com/reearth/reearth-flow/pull/725)) [`a3f3ab`](https://github.com/reearth/reearth-flow/commit/a3f3ab)
- Temp fix added for rjsf schema anyof type. ([#722](https://github.com/reearth/reearth-flow/pull/722)) [`c095f4`](https://github.com/reearth/reearth-flow/commit/c095f4)
- Prettier consolidateworkflow ([#723](https://github.com/reearth/reearth-flow/pull/723)) [`3d906d`](https://github.com/reearth/reearth-flow/commit/3d906d)
- Main workflow id should be UUID [`0940e5`](https://github.com/reearth/reearth-flow/commit/0940e5)
- EntryGraphId should be a UUID ([#720](https://github.com/reearth/reearth-flow/pull/720)) [`b040e9`](https://github.com/reearth/reearth-flow/commit/b040e9)
- Close for successful submission and no params message ([#713](https://github.com/reearth/reearth-flow/pull/713)) [`5fd42b`](https://github.com/reearth/reearth-flow/commit/5fd42b)
- Error around copy&#x2F;paste [`f297ce`](https://github.com/reearth/reearth-flow/commit/f297ce)
- Add nodes on resize of a batch node. ([#691](https://github.com/reearth/reearth-flow/pull/691)) [`f1275b`](https://github.com/reearth/reearth-flow/commit/f1275b)
- Removed dnd edge nodes without inputs &amp; outputs ([#704](https://github.com/reearth/reearth-flow/pull/704)) [`ed959c`](https://github.com/reearth/reearth-flow/commit/ed959c)
- Minwidth&#x2F;height inherit added for textarea ([#701](https://github.com/reearth/reearth-flow/pull/701)) [`4d54c0`](https://github.com/reearth/reearth-flow/commit/4d54c0)
- MinWidth + height added for note resize. ([#700](https://github.com/reearth/reearth-flow/pull/700)) [`0aabfb`](https://github.com/reearth/reearth-flow/commit/0aabfb)
- Select shows items in the list, small gap fixes for icons, d… ([#697](https://github.com/reearth/reearth-flow/pull/697)) [`5bab02`](https://github.com/reearth/reearth-flow/commit/5bab02)
- Copy pasting subworkflows ([#688](https://github.com/reearth/reearth-flow/pull/688)) [`1a5f0f`](https://github.com/reearth/reearth-flow/commit/1a5f0f)
- Copy and pasting batched nodes ([#686](https://github.com/reearth/reearth-flow/pull/686)) [`27e5aa`](https://github.com/reearth/reearth-flow/commit/27e5aa)
- Added NodePickerDIalog drag and drop for batch node adding ([#684](https://github.com/reearth/reearth-flow/pull/684)) [`dcff2c`](https://github.com/reearth/reearth-flow/commit/dcff2c)
- Dnd nodes directly into batch as children [`d0602d`](https://github.com/reearth/reearth-flow/commit/d0602d)
- Disable Redo &amp; Undo if no actions available ([#679](https://github.com/reearth/reearth-flow/pull/679)) [`3991f4`](https://github.com/reearth/reearth-flow/commit/3991f4)
- A few small issues ([#672](https://github.com/reearth/reearth-flow/pull/672)) [`6f877f`](https://github.com/reearth/reearth-flow/commit/6f877f)
- Changed workspaceleftpanel width from 250 to 280px ([#675](https://github.com/reearth/reearth-flow/pull/675)) [`19cd31`](https://github.com/reearth/reearth-flow/commit/19cd31)
- New main workflow added to yDoc on each refresh ([#666](https://github.com/reearth/reearth-flow/pull/666)) [`8fa160`](https://github.com/reearth/reearth-flow/commit/8fa160)
- Websocket server not being connected to [`79e622`](https://github.com/reearth/reearth-flow/commit/79e622)
- Remove websocket token param [`2d53b8`](https://github.com/reearth/reearth-flow/commit/2d53b8)
- Remove trailing comma from reearth config ([#659](https://github.com/reearth/reearth-flow/pull/659)) [`261f0e`](https://github.com/reearth/reearth-flow/commit/261f0e)
- Several fixes ([#627](https://github.com/reearth/reearth-flow/pull/627)) [`d5e292`](https://github.com/reearth/reearth-flow/commit/d5e292)
- Action dnd from actions list in left panel ([#412](https://github.com/reearth/reearth-flow/pull/412)) [`29ac63`](https://github.com/reearth/reearth-flow/commit/29ac63)
- Yjs init setup working with workflows, not single sets of nodes and edges ([#360](https://github.com/reearth/reearth-flow/pull/360)) [`a1d7cf`](https://github.com/reearth/reearth-flow/commit/a1d7cf)
- App loading + refactoring ([#340](https://github.com/reearth/reearth-flow/pull/340)) [`2d0480`](https://github.com/reearth/reearth-flow/commit/2d0480)
- Inconsistent app loading ([#296](https://github.com/reearth/reearth-flow/pull/296)) [`603b22`](https://github.com/reearth/reearth-flow/commit/603b22)
- Refactor Map [`4c0b9d`](https://github.com/reearth/reearth-flow/commit/4c0b9d)

#### ✨ Refactor

- Improve layout and styling across Workspace components ([#1602](https://github.com/reearth/reearth-flow/pull/1602)) [`17df18`](https://github.com/reearth/reearth-flow/commit/17df18)
- Streamline asset upload process ([#1569](https://github.com/reearth/reearth-flow/pull/1569)) [`22cf4f`](https://github.com/reearth/reearth-flow/commit/22cf4f)
- Tabular and Maplibre Optimizations [FLOW-FE-215] ([#1284](https://github.com/reearth/reearth-flow/pull/1284)) [`5ca069`](https://github.com/reearth/reearth-flow/commit/5ca069)
- Ui updates and code refactor ([#1098](https://github.com/reearth/reearth-flow/pull/1098)) [`4d8d24`](https://github.com/reearth/reearth-flow/commit/4d8d24)
- Move away from Y.Arrays to Y.Maps ([#1033](https://github.com/reearth/reearth-flow/pull/1033)) [`f65f83`](https://github.com/reearth/reearth-flow/commit/f65f83)
- Synchronized and cleaned node creation ([#694](https://github.com/reearth/reearth-flow/pull/694)) [`49c73a`](https://github.com/reearth/reearth-flow/commit/49c73a)
- Aligned closer with batch node and text size from 14px … ([#696](https://github.com/reearth/reearth-flow/pull/696)) [`29030e`](https://github.com/reearth/reearth-flow/commit/29030e)
- Add key action support for dialog navigation ([#674](https://github.com/reearth/reearth-flow/pull/674)) [`d439d0`](https://github.com/reearth/reearth-flow/commit/d439d0)
- Remove reearth core and cesium as dependencies in favour of maplibre ([#622](https://github.com/reearth/reearth-flow/pull/622)) [`ef5480`](https://github.com/reearth/reearth-flow/commit/ef5480)

#### Miscellaneous Tasks

- Dependencies Update November 2025 [FLOW-FE-284] ([#1680](https://github.com/reearth/reearth-flow/pull/1680)) [`2ab62f`](https://github.com/reearth/reearth-flow/commit/2ab62f)
- October Dependencies  Updates ([#1549](https://github.com/reearth/reearth-flow/pull/1549)) [`184621`](https://github.com/reearth/reearth-flow/commit/184621)
- September 2025 Dep Updates [FLOW-FE-239] ([#1408](https://github.com/reearth/reearth-flow/pull/1408)) [`be5701`](https://github.com/reearth/reearth-flow/commit/be5701)
- August Dep Updates [FLOW-FE-229] ([#1311](https://github.com/reearth/reearth-flow/pull/1311)) [`054780`](https://github.com/reearth/reearth-flow/commit/054780)
- July 2025 Dependencies Updates [FLOW-FE-183] ([#1281](https://github.com/reearth/reearth-flow/pull/1281)) [`ee55e1`](https://github.com/reearth/reearth-flow/commit/ee55e1)
- Attribution for react flow and cesium [FLOW-FE-219] ([#1267](https://github.com/reearth/reearth-flow/pull/1267)) [`0b9009`](https://github.com/reearth/reearth-flow/commit/0b9009)
- Eslint-plugin-better-tailwindcss setup [FLOW-FE-148] ([#1229](https://github.com/reearth/reearth-flow/pull/1229)) [`e14a43`](https://github.com/reearth/reearth-flow/commit/e14a43)
- Changed all phosphor icons to updated names ([#1227](https://github.com/reearth/reearth-flow/pull/1227)) [`b2ddb0`](https://github.com/reearth/reearth-flow/commit/b2ddb0)
- June Dependencies Update 2025 [FLOW-FE-165] ([#1216](https://github.com/reearth/reearth-flow/pull/1216)) [`003960`](https://github.com/reearth/reearth-flow/commit/003960)
- May 2025 Dependencies Update [FLOW-FE-159] ([#1170](https://github.com/reearth/reearth-flow/pull/1170)) [`4f2df9`](https://github.com/reearth/reearth-flow/commit/4f2df9)
- April 2025 dependencies updates [FLOW-FE-146] ([#1158](https://github.com/reearth/reearth-flow/pull/1158)) [`1762ab`](https://github.com/reearth/reearth-flow/commit/1762ab)
- Tailwind migration from 3.4 to 4 ([#1117](https://github.com/reearth/reearth-flow/pull/1117)) [`0a2b4e`](https://github.com/reearth/reearth-flow/commit/0a2b4e)
- Updated dependencies to latest versions for March 2025 ([#1082](https://github.com/reearth/reearth-flow/pull/1082)) [`13338f`](https://github.com/reearth/reearth-flow/commit/13338f)
- Add flow brand favicon url to reearth config json template ([#1090](https://github.com/reearth/reearth-flow/pull/1090)) [`fdc91f`](https://github.com/reearth/reearth-flow/commit/fdc91f)
- Move react-flow code into lib and cleanup ([#893](https://github.com/reearth/reearth-flow/pull/893)) [`60657b`](https://github.com/reearth/reearth-flow/commit/60657b)
- Feb Dependencies Update  ([#848](https://github.com/reearth/reearth-flow/pull/848)) [`0cde7c`](https://github.com/reearth/reearth-flow/commit/0cde7c)
- Update gql making projectId optional on deployments ([#761](https://github.com/reearth/reearth-flow/pull/761)) [`c29030`](https://github.com/reearth/reearth-flow/commit/c29030)
- Deps upgrade 20250106 ([#737](https://github.com/reearth/reearth-flow/pull/737)) [`e549d7`](https://github.com/reearth/reearth-flow/commit/e549d7)
- Update package.json [`142b6e`](https://github.com/reearth/reearth-flow/commit/142b6e)
- Replace randomId with uuid ([#714](https://github.com/reearth/reearth-flow/pull/714)) [`f53d08`](https://github.com/reearth/reearth-flow/commit/f53d08)
- Upgrade deps ([#698](https://github.com/reearth/reearth-flow/pull/698)) [`a1e504`](https://github.com/reearth/reearth-flow/commit/a1e504)
- Formatting making ci&#x2F;cd fail [`193a7a`](https://github.com/reearth/reearth-flow/commit/193a7a)
- Add websocket env var to reearth config temaplate ([#658](https://github.com/reearth/reearth-flow/pull/658)) [`aaf2b7`](https://github.com/reearth/reearth-flow/commit/aaf2b7)
- Upgrade deps ([#612](https://github.com/reearth/reearth-flow/pull/612)) [`62e843`](https://github.com/reearth/reearth-flow/commit/62e843)
- Optimize Dockerfile, set empty env vars correctly to reearth config file ([#578](https://github.com/reearth/reearth-flow/pull/578)) [`5422da`](https://github.com/reearth/reearth-flow/commit/5422da)
- Account Dialog bug fix: ([#527](https://github.com/reearth/reearth-flow/pull/527)) [`850eb4`](https://github.com/reearth/reearth-flow/commit/850eb4)
- Refactor some code, fix some stuff ([#495](https://github.com/reearth/reearth-flow/pull/495)) [`99653a`](https://github.com/reearth/reearth-flow/commit/99653a)
- Note&#x2F;Batch UI update ([#454](https://github.com/reearth/reearth-flow/pull/454)) [`00d0f1`](https://github.com/reearth/reearth-flow/commit/00d0f1)
- Prettier formating and github action ([#452](https://github.com/reearth/reearth-flow/pull/452)) [`10271b`](https://github.com/reearth/reearth-flow/commit/10271b)
- Update eslint config reearth with updated ruleset ([#443](https://github.com/reearth/reearth-flow/pull/443)) [`0fb470`](https://github.com/reearth/reearth-flow/commit/0fb470)
- Update vite-plugin-cesium and add base url ([#416](https://github.com/reearth/reearth-flow/pull/416)) [`889fbe`](https://github.com/reearth/reearth-flow/commit/889fbe)
- Refactor dialogs ([#436](https://github.com/reearth/reearth-flow/pull/436)) [`fdc603`](https://github.com/reearth/reearth-flow/commit/fdc603)
- Refactor dashboard main code + styles improvements ([#419](https://github.com/reearth/reearth-flow/pull/419)) [`a71a3c`](https://github.com/reearth/reearth-flow/commit/a71a3c)
- Filetree fixed ([#400](https://github.com/reearth/reearth-flow/pull/400)) [`703d74`](https://github.com/reearth/reearth-flow/commit/703d74)
- Upgrade deps and add file to ignore [`3a3a86`](https://github.com/reearth/reearth-flow/commit/3a3a86)
- Add prettier and format ([#395](https://github.com/reearth/reearth-flow/pull/395)) [`d709b6`](https://github.com/reearth/reearth-flow/commit/d709b6)
- Upgrade to eslint 9 ([#394](https://github.com/reearth/reearth-flow/pull/394)) [`29b507`](https://github.com/reearth/reearth-flow/commit/29b507)
- Add tests to yjs and sub workflow hooks ([#388](https://github.com/reearth/reearth-flow/pull/388)) [`50402a`](https://github.com/reearth/reearth-flow/commit/50402a)
- Tailwind background colors ([#358](https://github.com/reearth/reearth-flow/pull/358)) [`74ec6b`](https://github.com/reearth/reearth-flow/commit/74ec6b)
- Prettier for CSS ([#348](https://github.com/reearth/reearth-flow/pull/348)) [`a6ddce`](https://github.com/reearth/reearth-flow/commit/a6ddce)
- Tailwind eslint config ([#343](https://github.com/reearth/reearth-flow/pull/343)) [`d0e8fa`](https://github.com/reearth/reearth-flow/commit/d0e8fa)
- Refactor ui structure ([#342](https://github.com/reearth/reearth-flow/pull/342)) [`91344d`](https://github.com/reearth/reearth-flow/commit/91344d)
- Upgrade deps and fix issues around nodes ([#337](https://github.com/reearth/reearth-flow/pull/337)) [`9689b0`](https://github.com/reearth/reearth-flow/commit/9689b0)
- User Dialag styling changes ([#322](https://github.com/reearth/reearth-flow/pull/322)) [`3e006f`](https://github.com/reearth/reearth-flow/commit/3e006f)
- Upgrade React Flow to v12 (beta) ([#272](https://github.com/reearth/reearth-flow/pull/272)) [`543cce`](https://github.com/reearth/reearth-flow/commit/543cce)
- Refactor canvas and nodes ([#249](https://github.com/reearth/reearth-flow/pull/249)) [`9bc9b6`](https://github.com/reearth/reearth-flow/commit/9bc9b6)
- Refactor providers code ([#225](https://github.com/reearth/reearth-flow/pull/225)) [`c782ba`](https://github.com/reearth/reearth-flow/commit/c782ba)
- Deps upgrades ([#183](https://github.com/reearth/reearth-flow/pull/183)) [`760448`](https://github.com/reearth/reearth-flow/commit/760448)
- CI&#x2F;CD for ui ([#179](https://github.com/reearth/reearth-flow/pull/179)) [`05205c`](https://github.com/reearth/reearth-flow/commit/05205c)

### ui, api

#### Miscellaneous Tasks

- Update config for deployment ([#510](https://github.com/reearth/reearth-flow/pull/510)) [`3cdba9`](https://github.com/reearth/reearth-flow/commit/3cdba9)

### ui&#x2F;api

#### 🚀 Features

- Array typed project variable support ([#1446](https://github.com/reearth/reearth-flow/pull/1446)) [`213f97`](https://github.com/reearth/reearth-flow/commit/213f97)

### webscoket

#### 🚀 Features

- Enhance Redis stream management with new configuration options and trimming functionality ([#1465](https://github.com/reearth/reearth-flow/pull/1465)) [`3bdc17`](https://github.com/reearth/reearth-flow/commit/3bdc17)

### websocket

#### 🚀 Features

- Enhance document copying functionality to include source parameter ([#1468](https://github.com/reearth/reearth-flow/pull/1468)) [`359377`](https://github.com/reearth/reearth-flow/commit/359377)
- Use shared Redis stream for awareness and ydoc [FLOW-BE-211] ([#1420](https://github.com/reearth/reearth-flow/pull/1420)) [`e67bf2`](https://github.com/reearth/reearth-flow/commit/e67bf2)
- Add delete_awareness_stream method ([#1412](https://github.com/reearth/reearth-flow/pull/1412)) [`c97fc1`](https://github.com/reearth/reearth-flow/commit/c97fc1)
- Implement awareness auto-cleanup when users disconnect [FLOW-BE-210] ([#1404](https://github.com/reearth/reearth-flow/pull/1404)) [`ec4405`](https://github.com/reearth/reearth-flow/commit/ec4405)
- Add dynamic sleep duration based on awareness update count and increase batch size to 500 ([#1385](https://github.com/reearth/reearth-flow/pull/1385)) [`76f4b6`](https://github.com/reearth/reearth-flow/commit/76f4b6)
- Add 2s delay before cleanup in cleanup_empty_group [FLOW-BE-202] ([#1365](https://github.com/reearth/reearth-flow/pull/1365)) [`8ea763`](https://github.com/reearth/reearth-flow/commit/8ea763)
- Implement Redis-backed awareness sync for multi-instance support ([#1361](https://github.com/reearth/reearth-flow/pull/1361)) [`85f4f4`](https://github.com/reearth/reearth-flow/commit/85f4f4)
- Node deletion persistence issue where deleted nodes would reappear after page reload ([#1354](https://github.com/reearth/reearth-flow/pull/1354)) [`9b5a9a`](https://github.com/reearth/reearth-flow/commit/9b5a9a)
- Implement rollback and checkpointing for document updates ([#1225](https://github.com/reearth/reearth-flow/pull/1225)) [`7ac745`](https://github.com/reearth/reearth-flow/commit/7ac745)
- Add CORS support to WebSocket server ([#1212](https://github.com/reearth/reearth-flow/pull/1212)) [`6ec659`](https://github.com/reearth/reearth-flow/commit/6ec659)
- Add position validation for nodes before saving to gcs [FLOW-BE-145] ([#1205](https://github.com/reearth/reearth-flow/pull/1205)) [`ef695c`](https://github.com/reearth/reearth-flow/commit/ef695c)
- Add brotli compression [FLOW-BE-147] ([#1188](https://github.com/reearth/reearth-flow/pull/1188)) [`601879`](https://github.com/reearth/reearth-flow/commit/601879)
- Implement periodic sync task [FLOW-BE-131] ([#1157](https://github.com/reearth/reearth-flow/pull/1157)) [`966be8`](https://github.com/reearth/reearth-flow/commit/966be8)
- Introduce Publish struct to manage Redis updates and optimize message handling in BroadcastGroup and PING&#x2F;PONG logic [FLOW-BE-129] ([#1152](https://github.com/reearth/reearth-flow/pull/1152)) [`8ee524`](https://github.com/reearth/reearth-flow/commit/8ee524)
- Implement logarithmic trimming of updates in trim_updates method for optimized data management [FLOW-BE-128] ([#1149](https://github.com/reearth/reearth-flow/pull/1149)) [`2e477b`](https://github.com/reearth/reearth-flow/commit/2e477b)
- Add create_empty_stream_with_ttl method for stream initialization and TTL management[FLOW-BE-127] ([#1144](https://github.com/reearth/reearth-flow/pull/1144)) [`9ab7e6`](https://github.com/reearth/reearth-flow/commit/9ab7e6)
- Prevent processing empty GCS updates and improve Redis atomic operations [FLOW-BE-107] ([#1137](https://github.com/reearth/reearth-flow/pull/1137)) [`719843`](https://github.com/reearth/reearth-flow/commit/719843)
- Implement graceful shutdown with sufficient time for YDoc saving[FLOW-BE-92] ([#1035](https://github.com/reearth/reearth-flow/pull/1035)) [`290a2d`](https://github.com/reearth/reearth-flow/commit/290a2d)
- Enhance Redis update handling and storage management [`b90989`](https://github.com/reearth/reearth-flow/commit/b90989)
- Improve document state loading and update handling ([#970](https://github.com/reearth/reearth-flow/pull/970)) [`5bd92e`](https://github.com/reearth/reearth-flow/commit/5bd92e)
- Update GCS storage only on disconnect [`78638b`](https://github.com/reearth/reearth-flow/commit/78638b)
- Add optional authentication query support via feature flag ([#918](https://github.com/reearth/reearth-flow/pull/918)) [`86cb0c`](https://github.com/reearth/reearth-flow/commit/86cb0c)
- Add process_state_vector to return diff ([#653](https://github.com/reearth/reearth-flow/pull/653)) [`cafe7b`](https://github.com/reearth/reearth-flow/commit/cafe7b)
- Add support for merge update by user id ([#630](https://github.com/reearth/reearth-flow/pull/630)) [`079355`](https://github.com/reearth/reearth-flow/commit/079355)
- Add storage selection feature to enhance flexibility ([#626](https://github.com/reearth/reearth-flow/pull/626)) [`62d02a`](https://github.com/reearth/reearth-flow/commit/62d02a)
- Implement snapshot version control ([#621](https://github.com/reearth/reearth-flow/pull/621)) [`959fe9`](https://github.com/reearth/reearth-flow/commit/959fe9)
- Use edit_session_service in msg handler ([#615](https://github.com/reearth/reearth-flow/pull/615)) [`e9f1f2`](https://github.com/reearth/reearth-flow/commit/e9f1f2)
- Add redis docker for websocket service ([#575](https://github.com/reearth/reearth-flow/pull/575)) [`3e94c1`](https://github.com/reearth/reearth-flow/commit/3e94c1)
- Add support for project, snapshot, session services ([#525](https://github.com/reearth/reearth-flow/pull/525)) [`b21ed1`](https://github.com/reearth/reearth-flow/commit/b21ed1)
- Add local storage support for snapshots ([#505](https://github.com/reearth/reearth-flow/pull/505)) [`eccecb`](https://github.com/reearth/reearth-flow/commit/eccecb)
- Intro to socket support ([#408](https://github.com/reearth/reearth-flow/pull/408)) [`9aa083`](https://github.com/reearth/reearth-flow/commit/9aa083)
- Implement socket ([#318](https://github.com/reearth/reearth-flow/pull/318)) [`5d3d8e`](https://github.com/reearth/reearth-flow/commit/5d3d8e)
- Support GCS client ([#290](https://github.com/reearth/reearth-flow/pull/290)) [`45c884`](https://github.com/reearth/reearth-flow/commit/45c884)
- Add support for redis infra ([#235](https://github.com/reearth/reearth-flow/pull/235)) [`869e60`](https://github.com/reearth/reearth-flow/commit/869e60)
- Initial setup and domains ([#233](https://github.com/reearth/reearth-flow/pull/233)) [`0c679c`](https://github.com/reearth/reearth-flow/commit/0c679c)

#### 🔧 Bug Fixes

- Add duplicate data detection to prevent repeated writes ([#1520](https://github.com/reearth/reearth-flow/pull/1520)) [`25ac1e`](https://github.com/reearth/reearth-flow/commit/25ac1e)
- Remove get_latest handler from DocumentHandler and update routing ([#1513](https://github.com/reearth/reearth-flow/pull/1513)) [`bf8597`](https://github.com/reearth/reearth-flow/commit/bf8597)
- Implement locking mechanism for BroadcastGroup ([#1504](https://github.com/reearth/reearth-flow/pull/1504)) [`bdae05`](https://github.com/reearth/reearth-flow/commit/bdae05)
- Update Update decoding version in kv.rs from v2 to v1 ([#1488](https://github.com/reearth/reearth-flow/pull/1488)) [`00a167`](https://github.com/reearth/reearth-flow/commit/00a167)
- Improve document transaction handling in copy_document method ([#1477](https://github.com/reearth/reearth-flow/pull/1477)) [`8052aa`](https://github.com/reearth/reearth-flow/commit/8052aa)
- Streamline shutdown handling and remove  trimmer logic ([#1471](https://github.com/reearth/reearth-flow/pull/1471)) [`332bf3`](https://github.com/reearth/reearth-flow/commit/332bf3)
- Adjust configuration for authentication feature ([#1434](https://github.com/reearth/reearth-flow/pull/1434)) [`d0dbe5`](https://github.com/reearth/reearth-flow/commit/d0dbe5)
- Remove publish module and directly publish updates to Redis [`967ba0`](https://github.com/reearth/reearth-flow/commit/967ba0)
- Remove empty nodes check in map JSON validation ([#1348](https://github.com/reearth/reearth-flow/pull/1348)) [`a08d6d`](https://github.com/reearth/reearth-flow/commit/a08d6d)
- Allow empty nodes in map json value validation ([#1346](https://github.com/reearth/reearth-flow/pull/1346)) [`ed4ada`](https://github.com/reearth/reearth-flow/commit/ed4ada)
- Fix Ping-Pong Busy Loop [FLOW-BE-170] ([#1273](https://github.com/reearth/reearth-flow/pull/1273)) [`c6b12a`](https://github.com/reearth/reearth-flow/commit/c6b12a)
- Prevent txn deadlock by removing duplicate transaction calls [FLOW-BE-165] ([#1248](https://github.com/reearth/reearth-flow/pull/1248)) [`fc93c8`](https://github.com/reearth/reearth-flow/commit/fc93c8)
- Implement save_snapshot method for document state management [FLOW-BE-159] ([#1242](https://github.com/reearth/reearth-flow/pull/1242)) [`eb45e0`](https://github.com/reearth/reearth-flow/commit/eb45e0)
- Revert flush_to_gcs ([#1233](https://github.com/reearth/reearth-flow/pull/1233)) [`1afa58`](https://github.com/reearth/reearth-flow/commit/1afa58)
- Update SaveSnapshot to return boolean result on error [FLOW-BE-159] ([#1231](https://github.com/reearth/reearth-flow/pull/1231)) [`a29b06`](https://github.com/reearth/reearth-flow/commit/a29b06)
- SaveSnapshot mutation always returning true issue [FLOW-BE-159] ([#1224](https://github.com/reearth/reearth-flow/pull/1224)) [`a892b6`](https://github.com/reearth/reearth-flow/commit/a892b6)
- Prevent unnecessary updates ([#1184](https://github.com/reearth/reearth-flow/pull/1184)) [`d75d7d`](https://github.com/reearth/reearth-flow/commit/d75d7d)
- Enhance read_stream_data_in_batches method with read lock management and conditional stream deletion for improved concurrency handling [FLOW-BE-132] ([#1159](https://github.com/reearth/reearth-flow/pull/1159)) [`183a27`](https://github.com/reearth/reearth-flow/commit/183a27)
- Added lock management for OID to prevent data races[FLOW-BE-123] ([#1142](https://github.com/reearth/reearth-flow/pull/1142)) [`f7bebe`](https://github.com/reearth/reearth-flow/commit/f7bebe)
- Optimize slow initial Redis loading [FLOW-BE-107] ([#1096](https://github.com/reearth/reearth-flow/pull/1096)) [`abf9ab`](https://github.com/reearth/reearth-flow/commit/abf9ab)
- Increase batch size for broadcast group processing fr… ([#1092](https://github.com/reearth/reearth-flow/pull/1092)) [`f667ec`](https://github.com/reearth/reearth-flow/commit/f667ec)
- Improved cleanup logic to ensure proper disconnection[FLOW-BE-100] ([#1091](https://github.com/reearth/reearth-flow/pull/1091)) [`638c48`](https://github.com/reearth/reearth-flow/commit/638c48)
- Implement batched downloads for improved performance[FLOW-BE-106] ([#1087](https://github.com/reearth/reearth-flow/pull/1087)) [`133358`](https://github.com/reearth/reearth-flow/commit/133358)
- Clean the Redis stream after all users exit[FLOW-BE-100] ([#1080](https://github.com/reearth/reearth-flow/pull/1080)) [`571bf6`](https://github.com/reearth/reearth-flow/commit/571bf6)
- Update sorting logic[FLOW-BE-104] ([#1065](https://github.com/reearth/reearth-flow/pull/1065)) [`1b2508`](https://github.com/reearth/reearth-flow/commit/1b2508)
- Optimized the speed of Redis stream parallel processing[FLOW-BE-100] ([#1056](https://github.com/reearth/reearth-flow/pull/1056)) [`747e39`](https://github.com/reearth/reearth-flow/commit/747e39)
- Migrate from Redis Pub&#x2F;Sub to Redis Stream[FLOW-BE-100] ([#1055](https://github.com/reearth/reearth-flow/pull/1055)) [`de802a`](https://github.com/reearth/reearth-flow/commit/de802a)
- Update Redis instance registration TTL and comment out refresh logic ([#1051](https://github.com/reearth/reearth-flow/pull/1051)) [`0a146d`](https://github.com/reearth/reearth-flow/commit/0a146d)
- Improve document loading and initial save ([#1050](https://github.com/reearth/reearth-flow/pull/1050)) [`bdb1cb`](https://github.com/reearth/reearth-flow/commit/bdb1cb)
- Optimized the speed of getting the latest snapshot [FLOW-BE-98] ([#1049](https://github.com/reearth/reearth-flow/pull/1049)) [`931603`](https://github.com/reearth/reearth-flow/commit/931603)
- Enhance GCS object handling with pagination and common prefix logic ([#1048](https://github.com/reearth/reearth-flow/pull/1048)) [`e73495`](https://github.com/reearth/reearth-flow/commit/e73495)
- Reduce the probability of GCS data loss[FLOW-BE-93] ([#1042](https://github.com/reearth/reearth-flow/pull/1042)) [`19e609`](https://github.com/reearth/reearth-flow/commit/19e609)
- Fixed the issue where refreshing caused the global Redis lock to be released immediately [FLOW-BE-79] ([#1030](https://github.com/reearth/reearth-flow/pull/1030)) [`230c1f`](https://github.com/reearth/reearth-flow/commit/230c1f)
- Fixed the issue of long loading time[FLOW-BE-79] ([#1026](https://github.com/reearth/reearth-flow/pull/1026)) [`fff8e8`](https://github.com/reearth/reearth-flow/commit/fff8e8)
- Optimized the release of the Redis lock.[FLOW-BE-79] ([#1016](https://github.com/reearth/reearth-flow/pull/1016)) [`c0e5ca`](https://github.com/reearth/reearth-flow/commit/c0e5ca)
- Refine document initialization logic and prevent duplicate workflow creation [FLOW-BE-79] ([#1002](https://github.com/reearth/reearth-flow/pull/1002)) [`19df00`](https://github.com/reearth/reearth-flow/commit/19df00)
- Update Redis lock handler for better concurrency control ([#618](https://github.com/reearth/reearth-flow/pull/618)) [`c3ad6c`](https://github.com/reearth/reearth-flow/commit/c3ad6c)
- Fix blocking operation within an asynchronous context ([#589](https://github.com/reearth/reearth-flow/pull/589)) [`0f8d10`](https://github.com/reearth/reearth-flow/commit/0f8d10)
- Fix circular dependency ([#582](https://github.com/reearth/reearth-flow/pull/582)) [`85fcf4`](https://github.com/reearth/reearth-flow/commit/85fcf4)
- Use thiserror replace box err fix thread safety ([#533](https://github.com/reearth/reearth-flow/pull/533)) [`f198e8`](https://github.com/reearth/reearth-flow/commit/f198e8)
- Change &#x60;App::new()&#x60; to &#x60;App::default()&#x60; ([#472](https://github.com/reearth/reearth-flow/pull/472)) [`89f07a`](https://github.com/reearth/reearth-flow/commit/89f07a)

#### 📖 Documentation

- Remove unnecessary comments ([#295](https://github.com/reearth/reearth-flow/pull/295)) [`f74048`](https://github.com/reearth/reearth-flow/commit/f74048)

#### ⚡️ Performance

- Enhance Redis integration with batch publishing for updates and awareness ([#1592](https://github.com/reearth/reearth-flow/pull/1592)) [`56e33f`](https://github.com/reearth/reearth-flow/commit/56e33f)
- Optimize lock holding time in handle_msg method [FLOW-BE-107] ([#1130](https://github.com/reearth/reearth-flow/pull/1130)) [`34342d`](https://github.com/reearth/reearth-flow/commit/34342d)

#### ✨ Refactor

- Module structure to align with DDD principle ([#1555](https://github.com/reearth/reearth-flow/pull/1555)) [`fcf899`](https://github.com/reearth/reearth-flow/commit/fcf899)
- Reorganize modules and update Redis integration ([#1455](https://github.com/reearth/reearth-flow/pull/1455)) [`846ebe`](https://github.com/reearth/reearth-flow/commit/846ebe)
- Reorganize domain structure and introduce key-value store traits ([#1443](https://github.com/reearth/reearth-flow/pull/1443)) [`8e05b0`](https://github.com/reearth/reearth-flow/commit/8e05b0)
- Reorganize configuration and remove unused connection module ([#1432](https://github.com/reearth/reearth-flow/pull/1432)) [`709c04`](https://github.com/reearth/reearth-flow/commit/709c04)
- Streamline GCS save logic and Redis stream trimming process ([#1359](https://github.com/reearth/reearth-flow/pull/1359)) [`4cf72e`](https://github.com/reearth/reearth-flow/commit/4cf72e)
- Simplify string formatting in various modules ([#1254](https://github.com/reearth/reearth-flow/pull/1254)) [`c9175e`](https://github.com/reearth/reearth-flow/commit/c9175e)
- Replace flush mechanism with new data trigger for publishing updates [FLOW-BE-158] ([#1219](https://github.com/reearth/reearth-flow/pull/1219)) [`6a8449`](https://github.com/reearth/reearth-flow/commit/6a8449)
- Update listen method to be asynchronous and enhance Redis connection handling in Publish struct [FLOW-BE-131] ([#1154](https://github.com/reearth/reearth-flow/pull/1154)) [`b24a52`](https://github.com/reearth/reearth-flow/commit/b24a52)
- Migrate from XGROUP READ to XREAD[FLOW-BE-124] ([#1143](https://github.com/reearth/reearth-flow/pull/1143)) [`25f9e3`](https://github.com/reearth/reearth-flow/commit/25f9e3)
- Increase buffer size and add sleep duration in BroadcastGroup for improved message handling ([#1140](https://github.com/reearth/reearth-flow/pull/1140)) [`998f8f`](https://github.com/reearth/reearth-flow/commit/998f8f)
- Update state encoding [FLOW-BE-107] ([#1093](https://github.com/reearth/reearth-flow/pull/1093)) [`e45465`](https://github.com/reearth/reearth-flow/commit/e45465)
- Adjust buffer capacity and improve document handling timing ([#1052](https://github.com/reearth/reearth-flow/pull/1052)) [`1074c6`](https://github.com/reearth/reearth-flow/commit/1074c6)
- Added YDoc length checking and deletion immediately save when YDoc length equals 1 [FLOW-BE-79] ([#1031](https://github.com/reearth/reearth-flow/pull/1031)) [`3c6f95`](https://github.com/reearth/reearth-flow/commit/3c6f95)
- Enhance connection management and initial state handling ([#1029](https://github.com/reearth/reearth-flow/pull/1029)) [`de1bbd`](https://github.com/reearth/reearth-flow/commit/de1bbd)
- Improve BroadcastGroup shutdown and connection m… ([#989](https://github.com/reearth/reearth-flow/pull/989)) [`05fdd6`](https://github.com/reearth/reearth-flow/commit/05fdd6)
- Add redis stream support ([#987](https://github.com/reearth/reearth-flow/pull/987)) [`8c8707`](https://github.com/reearth/reearth-flow/commit/8c8707)
- Improve Redis pub&#x2F;sub connection handling ([#984](https://github.com/reearth/reearth-flow/pull/984)) [`9a13b2`](https://github.com/reearth/reearth-flow/commit/9a13b2)
- Simplify GCS storage upload ([#967](https://github.com/reearth/reearth-flow/pull/967)) [`e97fbf`](https://github.com/reearth/reearth-flow/commit/e97fbf)
- Migrate from gRPC to Thrift for authentication service  ([#926](https://github.com/reearth/reearth-flow/pull/926)) [`ba71c6`](https://github.com/reearth/reearth-flow/commit/ba71c6)
- Reorganize websocket handlers and middleware int… ([#642](https://github.com/reearth/reearth-flow/pull/642)) [`825cd1`](https://github.com/reearth/reearth-flow/commit/825cd1)

#### Miscellaneous Tasks

- Enhance Redis interaction and cleanup logic in BroadcastGroup ([#1427](https://github.com/reearth/reearth-flow/pull/1427)) [`21b4c8`](https://github.com/reearth/reearth-flow/commit/21b4c8)
- Update delay from 2s to 5s ([#1375](https://github.com/reearth/reearth-flow/pull/1375)) [`947364`](https://github.com/reearth/reearth-flow/commit/947364)
- Update interval time from 50 to 20 ([#1376](https://github.com/reearth/reearth-flow/pull/1376)) [`1b658d`](https://github.com/reearth/reearth-flow/commit/1b658d)
- Optimize document load time ([#1243](https://github.com/reearth/reearth-flow/pull/1243)) [`488b45`](https://github.com/reearth/reearth-flow/commit/488b45)
- Improve Redis connection handling in broadcast updates [FLOW-BE-107] ([#1119](https://github.com/reearth/reearth-flow/pull/1119)) [`24af84`](https://github.com/reearth/reearth-flow/commit/24af84)
- Remove pending_updates [FLOW-BE-100] ([#1073](https://github.com/reearth/reearth-flow/pull/1073)) [`9f3075`](https://github.com/reearth/reearth-flow/commit/9f3075)
- Simplify Redis message retrieval and ack [FLOW-BE-100] ([#1068](https://github.com/reearth/reearth-flow/pull/1068)) [`f19194`](https://github.com/reearth/reearth-flow/commit/f19194)
- Bump version [FLOW-BE-79] ([#1025](https://github.com/reearth/reearth-flow/pull/1025)) [`458144`](https://github.com/reearth/reearth-flow/commit/458144)
- Reduced data transmission and improved Redis speed  ([#999](https://github.com/reearth/reearth-flow/pull/999)) [`e4611e`](https://github.com/reearth/reearth-flow/commit/e4611e)
- Revert to previous version due to bugs ([#993](https://github.com/reearth/reearth-flow/pull/993)) [`eba1f3`](https://github.com/reearth/reearth-flow/commit/eba1f3)
- Simplify Redis stream handling and update storage [FLOW_BE_68] [`b54bc5`](https://github.com/reearth/reearth-flow/commit/b54bc5)
- Optimize Redis operations with atomic pipeline [FLOW-BE-68] ([#990](https://github.com/reearth/reearth-flow/pull/990)) [`52b9a0`](https://github.com/reearth/reearth-flow/commit/52b9a0)
- Update websocket configuration env name ([#944](https://github.com/reearth/reearth-flow/pull/944)) [`5373c7`](https://github.com/reearth/reearth-flow/commit/5373c7)
- Build with no default features in Dockerfile ([#917](https://github.com/reearth/reearth-flow/pull/917)) [`d320cc`](https://github.com/reearth/reearth-flow/commit/d320cc)
- Remove bucket existence check and update GCS client auth ([#915](https://github.com/reearth/reearth-flow/pull/915)) [`98c209`](https://github.com/reearth/reearth-flow/commit/98c209)
- Fix GCS client configuration handling ([#914](https://github.com/reearth/reearth-flow/pull/914)) [`605c41`](https://github.com/reearth/reearth-flow/commit/605c41)
- Simplify GCS endpoint configuration handling ([#913](https://github.com/reearth/reearth-flow/pull/913)) [`5c7468`](https://github.com/reearth/reearth-flow/commit/5c7468)
- Improve GCS endpoint configuration handling ([#912](https://github.com/reearth/reearth-flow/pull/912)) [`a9e91e`](https://github.com/reearth/reearth-flow/commit/a9e91e)
- Improve error handling in broadcast group initialization ([#910](https://github.com/reearth/reearth-flow/pull/910)) [`fefa1f`](https://github.com/reearth/reearth-flow/commit/fefa1f)
- Update websocket server to yrs-warp ([#786](https://github.com/reearth/reearth-flow/pull/786)) [`895cde`](https://github.com/reearth/reearth-flow/commit/895cde)
- Bump version ([#639](https://github.com/reearth/reearth-flow/pull/639)) [`0d2f9f`](https://github.com/reearth/reearth-flow/commit/0d2f9f)
- Fixed the issue of too many arguments in ProjectSnapshot ([#503](https://github.com/reearth/reearth-flow/pull/503)) [`b46945`](https://github.com/reearth/reearth-flow/commit/b46945)

### websoket

#### 🚀 Features

- Add examples for edit session service and fix some bug ([#586](https://github.com/reearth/reearth-flow/pull/586)) [`29cb55`](https://github.com/reearth/reearth-flow/commit/29cb55)

### worker

#### 🚀 Features

- Implement user-facing log system ([#1222](https://github.com/reearth/reearth-flow/pull/1222)) [`38bf3d`](https://github.com/reearth/reearth-flow/commit/38bf3d)
- Add logging for worker start and job completion; rename workflow file for consistency ([#815](https://github.com/reearth/reearth-flow/pull/815)) [`c7e64d`](https://github.com/reearth/reearth-flow/commit/c7e64d)
- Add new event schemas and update topic configuration in compose file ([#603](https://github.com/reearth/reearth-flow/pull/603)) [`7234d5`](https://github.com/reearth/reearth-flow/commit/7234d5)
- Add metadata types and logging setup and update asset download logic ([#599](https://github.com/reearth/reearth-flow/pull/599)) [`b5e6b0`](https://github.com/reearth/reearth-flow/commit/b5e6b0)
- Add compose.yml for pubsub and gcs emulators ([#594](https://github.com/reearth/reearth-flow/pull/594)) [`501a91`](https://github.com/reearth/reearth-flow/commit/501a91)
- Add add_feature to metadata ([#497](https://github.com/reearth/reearth-flow/pull/497)) [`39802f`](https://github.com/reearth/reearth-flow/commit/39802f)
- Sink mvt ([#445](https://github.com/reearth/reearth-flow/pull/445)) [`c065fc`](https://github.com/reearth/reearth-flow/commit/c065fc)
- Enhance workflow with new attribute aggregators and file writers for error handling ([#517](https://github.com/reearth/reearth-flow/pull/517)) [`bc8c60`](https://github.com/reearth/reearth-flow/commit/bc8c60)
- Add completeGrouped property and refactor geometry processors for grouped handling ([#515](https://github.com/reearth/reearth-flow/pull/515)) [`594ce4`](https://github.com/reearth/reearth-flow/commit/594ce4)
- Add merger module and update attribute handling in FeatureMerger ([#514](https://github.com/reearth/reearth-flow/pull/514)) [`253ffd`](https://github.com/reearth/reearth-flow/commit/253ffd)
- Streamline feature storage and add append methods ([#513](https://github.com/reearth/reearth-flow/pull/513)) [`3bc4bd`](https://github.com/reearth/reearth-flow/commit/3bc4bd)
- Add CityGmlGeometryLodFilter processor for geometry ([#501](https://github.com/reearth/reearth-flow/pull/501)) [`e9c373`](https://github.com/reearth/reearth-flow/commit/e9c373)
- Add collection module to engine ([#484](https://github.com/reearth/reearth-flow/pull/484)) [`bddcc8`](https://github.com/reearth/reearth-flow/commit/bddcc8)
- Add async runner for worker runtime ([#469](https://github.com/reearth/reearth-flow/pull/469)) [`8d5979`](https://github.com/reearth/reearth-flow/commit/8d5979)
- Fix 3dtiles ([#459](https://github.com/reearth/reearth-flow/pull/459)) [`f60102`](https://github.com/reearth/reearth-flow/commit/f60102)
- Plateau gis quality checker application ([#467](https://github.com/reearth/reearth-flow/pull/467)) [`6ff774`](https://github.com/reearth/reearth-flow/commit/6ff774)
- Update plateau gis quality checker ([#463](https://github.com/reearth/reearth-flow/pull/463)) [`189737`](https://github.com/reearth/reearth-flow/commit/189737)
- Update plateau gis quality checker ([#461](https://github.com/reearth/reearth-flow/pull/461)) [`da8418`](https://github.com/reearth/reearth-flow/commit/da8418)
- Add plateau gis quality checker ([#456](https://github.com/reearth/reearth-flow/pull/456)) [`d70ac4`](https://github.com/reearth/reearth-flow/commit/d70ac4)
- Add dimension filter action ([#453](https://github.com/reearth/reearth-flow/pull/453)) [`8f318c`](https://github.com/reearth/reearth-flow/commit/8f318c)
- Add event system for worker runtime ([#446](https://github.com/reearth/reearth-flow/pull/446)) [`61b43c`](https://github.com/reearth/reearth-flow/commit/61b43c)
- Update file paths and names for worker modules ([#444](https://github.com/reearth/reearth-flow/pull/444)) [`f1dd6c`](https://github.com/reearth/reearth-flow/commit/f1dd6c)
- Add geojson conversion module ([#442](https://github.com/reearth/reearth-flow/pull/442)) [`4d9da8`](https://github.com/reearth/reearth-flow/commit/4d9da8)
- Add cesium3dtiles ([#424](https://github.com/reearth/reearth-flow/pull/424)) [`ebfcee`](https://github.com/reearth/reearth-flow/commit/ebfcee)
- Update edge id for worker runtime ([#437](https://github.com/reearth/reearth-flow/pull/437)) [`6c7b2d`](https://github.com/reearth/reearth-flow/commit/6c7b2d)
- Add dissolver module to action-processor ([#435](https://github.com/reearth/reearth-flow/pull/435)) [`990e07`](https://github.com/reearth/reearth-flow/commit/990e07)
- Update attribute module structure and calculationValue handling ([#431](https://github.com/reearth/reearth-flow/pull/431)) [`2e9deb`](https://github.com/reearth/reearth-flow/commit/2e9deb)
- Increase num_threads to 20 in AttributeAggregator ([#429](https://github.com/reearth/reearth-flow/pull/429)) [`442a5d`](https://github.com/reearth/reearth-flow/commit/442a5d)
- Update module names in worker&#x2F;examples&#x2F;plateau&#x2F;testdata&#x2F;graphs ([#428](https://github.com/reearth/reearth-flow/pull/428)) [`3b8ea0`](https://github.com/reearth/reearth-flow/commit/3b8ea0)
- Add TranXlinkChecker processor for plateau ([#427](https://github.com/reearth/reearth-flow/pull/427)) [`f14604`](https://github.com/reearth/reearth-flow/commit/f14604)
- Update attribute module structure ([#426](https://github.com/reearth/reearth-flow/pull/426)) [`f98711`](https://github.com/reearth/reearth-flow/commit/f98711)
- Update attribute module structure ([#425](https://github.com/reearth/reearth-flow/pull/425)) [`160884`](https://github.com/reearth/reearth-flow/commit/160884)
- Add file module for action processor ([#421](https://github.com/reearth/reearth-flow/pull/421)) [`2217a1`](https://github.com/reearth/reearth-flow/commit/2217a1)
- Add info_span and error_span methods to NodeContext ([#420](https://github.com/reearth/reearth-flow/pull/420)) [`b0c11f`](https://github.com/reearth/reearth-flow/commit/b0c11f)
- Update example feature transformer to use a different workflow.yml ([#418](https://github.com/reearth/reearth-flow/pull/418)) [`fe1da1`](https://github.com/reearth/reearth-flow/commit/fe1da1)
- Add new actions to quality-check workflow ([#417](https://github.com/reearth/reearth-flow/pull/417)) [`8c75fc`](https://github.com/reearth/reearth-flow/commit/8c75fc)
- Add make gltf ([#379](https://github.com/reearth/reearth-flow/pull/379)) [`ce0bcf`](https://github.com/reearth/reearth-flow/commit/ce0bcf)
- Add AreaOnAreaOverlayer action to quality-check workflow ([#415](https://github.com/reearth/reearth-flow/pull/415)) [`5c2939`](https://github.com/reearth/reearth-flow/commit/5c2939)
- Update bufferable module for geometry ([#413](https://github.com/reearth/reearth-flow/pull/413)) [`1f7fec`](https://github.com/reearth/reearth-flow/commit/1f7fec)
- Add elevation extractor to geometry module ([#410](https://github.com/reearth/reearth-flow/pull/410)) [`f32870`](https://github.com/reearth/reearth-flow/commit/f32870)
- Update line on line overlayer processor ([#407](https://github.com/reearth/reearth-flow/pull/407)) [`4ef988`](https://github.com/reearth/reearth-flow/commit/4ef988)
- Add lineString coercer to GeometryCoercer ([#402](https://github.com/reearth/reearth-flow/pull/402)) [`82fdcc`](https://github.com/reearth/reearth-flow/commit/82fdcc)
- Add doc_action module and update dependencies ([#396](https://github.com/reearth/reearth-flow/pull/396)) [`47dbcd`](https://github.com/reearth/reearth-flow/commit/47dbcd)
- Remove redundant code in closed_curve_filter.rs, line_on_line_overlayer.rs, coercer.rs, and hole_extractor.rs ([#390](https://github.com/reearth/reearth-flow/pull/390)) [`b9a592`](https://github.com/reearth/reearth-flow/commit/b9a592)
- Add feature creator for source ([#386](https://github.com/reearth/reearth-flow/pull/386)) [`81ccc1`](https://github.com/reearth/reearth-flow/commit/81ccc1)
- Modify duplicate points validation to Polygon ([#383](https://github.com/reearth/reearth-flow/pull/383)) [`f5e95f`](https://github.com/reearth/reearth-flow/commit/f5e95f)
- Add GeometryValueFilter module ([#380](https://github.com/reearth/reearth-flow/pull/380)) [`14b004`](https://github.com/reearth/reearth-flow/commit/14b004)
- Add quality check workflow for 02-bldg-l_7_8_9_11_13_lod0 ([#373](https://github.com/reearth/reearth-flow/pull/373)) [`755cc2`](https://github.com/reearth/reearth-flow/commit/755cc2)
- Update attribute aggregator parameters in actions schema ([#371](https://github.com/reearth/reearth-flow/pull/371)) [`33a023`](https://github.com/reearth/reearth-flow/commit/33a023)
- Update attribute merger parameters in actions schema ([#369](https://github.com/reearth/reearth-flow/pull/369)) [`6f188d`](https://github.com/reearth/reearth-flow/commit/6f188d)
- Update attribute aggregator parameters in actions schema ([#368](https://github.com/reearth/reearth-flow/pull/368)) [`e91012`](https://github.com/reearth/reearth-flow/commit/e91012)
- Add action plateau processor crate ([#365](https://github.com/reearth/reearth-flow/pull/365)) [`a14fe1`](https://github.com/reearth/reearth-flow/commit/a14fe1)
- Add factory module for built-in action factories ([#363](https://github.com/reearth/reearth-flow/pull/363)) [`8b0391`](https://github.com/reearth/reearth-flow/commit/8b0391)
- Update example feature transformer to use l_bldg_04_05.yml instead of t_bldg_06.yml ([#361](https://github.com/reearth/reearth-flow/pull/361)) [`9af57f`](https://github.com/reearth/reearth-flow/commit/9af57f)
- Update worker example feature transformer to use t_bldg_06.yml ([#356](https://github.com/reearth/reearth-flow/pull/356)) [`5cf392`](https://github.com/reearth/reearth-flow/commit/5cf392)
- Add BuildingInstallationGeometryTypeExtractor module ([#355](https://github.com/reearth/reearth-flow/pull/355)) [`cacf7c`](https://github.com/reearth/reearth-flow/commit/cacf7c)
- Add Geometry refiner ([#350](https://github.com/reearth/reearth-flow/pull/350)) [`c80c28`](https://github.com/reearth/reearth-flow/commit/c80c28)
- Modify eval-expr for feature ([#352](https://github.com/reearth/reearth-flow/pull/352)) [`11e1b3`](https://github.com/reearth/reearth-flow/commit/11e1b3)
- Add statistics calculator module for attribute processing ([#345](https://github.com/reearth/reearth-flow/pull/345)) [`a14c52`](https://github.com/reearth/reearth-flow/commit/a14c52)
- Add Bounds extractor ([#339](https://github.com/reearth/reearth-flow/pull/339)) [`0443c2`](https://github.com/reearth/reearth-flow/commit/0443c2)
- Add RhaiCaller module for executing Rhai scripts ([#336](https://github.com/reearth/reearth-flow/pull/336)) [`9e0c8c`](https://github.com/reearth/reearth-flow/commit/9e0c8c)
- Add serde_json dependency and new echo module ([#335](https://github.com/reearth/reearth-flow/pull/335)) [`197ef1`](https://github.com/reearth/reearth-flow/commit/197ef1)
- Add json and xml modules  ([#334](https://github.com/reearth/reearth-flow/pull/334)) [`6d58e0`](https://github.com/reearth/reearth-flow/commit/6d58e0)
- Attribute Flattener ([#302](https://github.com/reearth/reearth-flow/pull/302)) [`ad4cb5`](https://github.com/reearth/reearth-flow/commit/ad4cb5)
- Add cityGmlAttributes to Feature attributes in citygml.rs and citygml.rs ([#329](https://github.com/reearth/reearth-flow/pull/329)) [`a285af`](https://github.com/reearth/reearth-flow/commit/a285af)
- Add clipper module for geometry operations ([#328](https://github.com/reearth/reearth-flow/pull/328)) [`d2572a`](https://github.com/reearth/reearth-flow/commit/d2572a)
- Add support for null values in epsgCode field ([#327](https://github.com/reearth/reearth-flow/pull/327)) [`52c538`](https://github.com/reearth/reearth-flow/commit/52c538)
- Add &#x60;proj&#x60; module for geometry projection ([#326](https://github.com/reearth/reearth-flow/pull/326)) [`9a4b6b`](https://github.com/reearth/reearth-flow/commit/9a4b6b)
- Add three-dimensional rotation module for geometry processing ([#324](https://github.com/reearth/reearth-flow/pull/324)) [`02f427`](https://github.com/reearth/reearth-flow/commit/02f427)
- Add CenterPointReplacer module for geometry processing ([#320](https://github.com/reearth/reearth-flow/pull/320)) [`ed706c`](https://github.com/reearth/reearth-flow/commit/ed706c)
- Add centroid module for geometry processing ([#319](https://github.com/reearth/reearth-flow/pull/319)) [`ad5119`](https://github.com/reearth/reearth-flow/commit/ad5119)
- Add vertex remover module for geometry processing ([#317](https://github.com/reearth/reearth-flow/pull/317)) [`a5ddc9`](https://github.com/reearth/reearth-flow/commit/a5ddc9)
- Add simplify module for geometry processing ([#316](https://github.com/reearth/reearth-flow/pull/316)) [`8a3630`](https://github.com/reearth/reearth-flow/commit/8a3630)
- Add support for calculating euclidean length of lines, line strings, and multi-line strings ([#315](https://github.com/reearth/reearth-flow/pull/315)) [`16a736`](https://github.com/reearth/reearth-flow/commit/16a736)
- Add closed curve filter module for geometry processing ([#314](https://github.com/reearth/reearth-flow/pull/314)) [`3cc0eb`](https://github.com/reearth/reearth-flow/commit/3cc0eb)
- Add insert_map_element function to collection module ([#311](https://github.com/reearth/reearth-flow/pull/311)) [`2a4d82`](https://github.com/reearth/reearth-flow/commit/2a4d82)
- Add replacer module for geometry processing ([#308](https://github.com/reearth/reearth-flow/pull/308)) [`3cb576`](https://github.com/reearth/reearth-flow/commit/3cb576)
- Add area on area overlayer processor ([#307](https://github.com/reearth/reearth-flow/pull/307)) [`479c85`](https://github.com/reearth/reearth-flow/commit/479c85)
- Add conversion from 3D to 2D types ([#306](https://github.com/reearth/reearth-flow/pull/306)) [`55f661`](https://github.com/reearth/reearth-flow/commit/55f661)
- Add bufferable module ([#297](https://github.com/reearth/reearth-flow/pull/297)) [`a726e2`](https://github.com/reearth/reearth-flow/commit/a726e2)
- Add convex hull algorithm ([#294](https://github.com/reearth/reearth-flow/pull/294)) [`6cf01b`](https://github.com/reearth/reearth-flow/commit/6cf01b)
- Add boolean operations module ([#293](https://github.com/reearth/reearth-flow/pull/293)) [`86ce75`](https://github.com/reearth/reearth-flow/commit/86ce75)
- Add max lod extractor ([#284](https://github.com/reearth/reearth-flow/pull/284)) [`aac2af`](https://github.com/reearth/reearth-flow/commit/aac2af)
- Optimize coordinate position calculation ([#289](https://github.com/reearth/reearth-flow/pull/289)) [`ebc8d3`](https://github.com/reearth/reearth-flow/commit/ebc8d3)
- Add numerical stability test for polygon area calculation ([#288](https://github.com/reearth/reearth-flow/pull/288)) [`aa42c6`](https://github.com/reearth/reearth-flow/commit/aa42c6)
- Add attributeFeature output port to schema&#x2F;actions.json ([#286](https://github.com/reearth/reearth-flow/pull/286)) [`5ab0d9`](https://github.com/reearth/reearth-flow/commit/5ab0d9)
- Add rhai crate for scripting support ([#285](https://github.com/reearth/reearth-flow/pull/285)) [`4e89c4`](https://github.com/reearth/reearth-flow/commit/4e89c4)
- Add LineOnLineOverlayer module to geometry crate ([#283](https://github.com/reearth/reearth-flow/pull/283)) [`95df8b`](https://github.com/reearth/reearth-flow/commit/95df8b)
- Add GeometryCoercer module to handle geometry coercion ([#281](https://github.com/reearth/reearth-flow/pull/281)) [`78bbd0`](https://github.com/reearth/reearth-flow/commit/78bbd0)
- Add CSV support to feature file readers ([#279](https://github.com/reearth/reearth-flow/pull/279)) [`dee0fc`](https://github.com/reearth/reearth-flow/commit/dee0fc)
- Add HoleExtractor module to geometry ([#277](https://github.com/reearth/reearth-flow/pull/277)) [`4db3e4`](https://github.com/reearth/reearth-flow/commit/4db3e4)
- Add PlanarityFilter module to geometry ([#273](https://github.com/reearth/reearth-flow/pull/273)) [`5f2d4b`](https://github.com/reearth/reearth-flow/commit/5f2d4b)
- Add HoleCounter module to geometry ([#267](https://github.com/reearth/reearth-flow/pull/267)) [`1998a9`](https://github.com/reearth/reearth-flow/commit/1998a9)
- Add num-traits crate to dependencies for worker and geometry modules ([#266](https://github.com/reearth/reearth-flow/pull/266)) [`262d48`](https://github.com/reearth/reearth-flow/commit/262d48)
- Add schema-action and schema-workflow commands to CLI ([#265](https://github.com/reearth/reearth-flow/pull/265)) [`97e51b`](https://github.com/reearth/reearth-flow/commit/97e51b)
- Add approx crate to dependencies for geometry and action-processor modules ([#264](https://github.com/reearth/reearth-flow/pull/264)) [`c03313`](https://github.com/reearth/reearth-flow/commit/c03313)
- Add Default trait to Coordinate&lt;T, Z&gt; ([#263](https://github.com/reearth/reearth-flow/pull/263)) [`1259f4`](https://github.com/reearth/reearth-flow/commit/1259f4)
- Add approx crate to dependencies for geometry and action-processor modules ([#260](https://github.com/reearth/reearth-flow/pull/260)) [`474198`](https://github.com/reearth/reearth-flow/commit/474198)
- Add orientation_extractor module to geometry ([#259](https://github.com/reearth/reearth-flow/pull/259)) [`d53e80`](https://github.com/reearth/reearth-flow/commit/d53e80)
- Add environment variable for cityGmlPath in worker ([#255](https://github.com/reearth/reearth-flow/pull/255)) [`a8cced`](https://github.com/reearth/reearth-flow/commit/a8cced)
- Add parking_lot crate to dependencies and implement sweep algorithm module ([#254](https://github.com/reearth/reearth-flow/pull/254)) [`b0d518`](https://github.com/reearth/reearth-flow/commit/b0d518)
- Add Strum and Strum_macros crates to geometry and action-processor dependencies ([#253](https://github.com/reearth/reearth-flow/pull/253)) [`0d92ee`](https://github.com/reearth/reearth-flow/commit/0d92ee)
- Add geometry extractor module ([#252](https://github.com/reearth/reearth-flow/pull/252)) [`9dc203`](https://github.com/reearth/reearth-flow/commit/9dc203)
- Add two_dimention_forcer module to geometry module ([#251](https://github.com/reearth/reearth-flow/pull/251)) [`c59142`](https://github.com/reearth/reearth-flow/commit/c59142)
- Add rstar crate to geometry dependencies ([#250](https://github.com/reearth/reearth-flow/pull/250)) [`4ed48e`](https://github.com/reearth/reearth-flow/commit/4ed48e)
- Add contains module to algorithm crate ([#246](https://github.com/reearth/reearth-flow/pull/246)) [`6e6151`](https://github.com/reearth/reearth-flow/commit/6e6151)
- Add validation module to the types crate ([#244](https://github.com/reearth/reearth-flow/pull/244)) [`d9f126`](https://github.com/reearth/reearth-flow/commit/d9f126)
- Support reading workflow from stdin ([#242](https://github.com/reearth/reearth-flow/pull/242)) [`291d50`](https://github.com/reearth/reearth-flow/commit/291d50)
- Add reprojection processor ([#239](https://github.com/reearth/reearth-flow/pull/239)) [`03a3e6`](https://github.com/reearth/reearth-flow/commit/03a3e6)
- Add bounded_by field to CityGML parsing ([#238](https://github.com/reearth/reearth-flow/pull/238)) [`12a83c`](https://github.com/reearth/reearth-flow/commit/12a83c)
- Add splitter module to the geometry crate ([#234](https://github.com/reearth/reearth-flow/pull/234)) [`e17dda`](https://github.com/reearth/reearth-flow/commit/e17dda)
- Add geometry_collection module to the geometry crate ([#232](https://github.com/reearth/reearth-flow/pull/232)) [`ea0292`](https://github.com/reearth/reearth-flow/commit/ea0292)
- Add unmatched_xlink_detector action processor ([#226](https://github.com/reearth/reearth-flow/pull/226)) [`02e2ad`](https://github.com/reearth/reearth-flow/commit/02e2ad)
- Add reader module for CityGML files ([#224](https://github.com/reearth/reearth-flow/pull/224)) [`d64686`](https://github.com/reearth/reearth-flow/commit/d64686)
- Add tracing to workflow runner ([#221](https://github.com/reearth/reearth-flow/pull/221)) [`cca8f9`](https://github.com/reearth/reearth-flow/commit/cca8f9)
- Add EdgeId type for routing in Node module ([#218](https://github.com/reearth/reearth-flow/pull/218)) [`b1ca98`](https://github.com/reearth/reearth-flow/commit/b1ca98)
- Update XML validator workflow to use new XML file ([#216](https://github.com/reearth/reearth-flow/pull/216)) [`19c024`](https://github.com/reearth/reearth-flow/commit/19c024)
- Update XML validator workflow to use new XML file ([#215](https://github.com/reearth/reearth-flow/pull/215)) [`a4095b`](https://github.com/reearth/reearth-flow/commit/a4095b)
- Add file info extractor action ([#214](https://github.com/reearth/reearth-flow/pull/214)) [`844c97`](https://github.com/reearth/reearth-flow/commit/844c97)
- Add json schema and action meta info ([#210](https://github.com/reearth/reearth-flow/pull/210)) [`b207f5`](https://github.com/reearth/reearth-flow/commit/b207f5)
- Update thread pool size for processors [`620d0e`](https://github.com/reearth/reearth-flow/commit/620d0e)
- Update thread pool size for processors ([#208](https://github.com/reearth/reearth-flow/pull/208)) [`cef21b`](https://github.com/reearth/reearth-flow/commit/cef21b)
- Add executor module and related components ([#198](https://github.com/reearth/reearth-flow/pull/198)) [`2eaf8e`](https://github.com/reearth/reearth-flow/commit/2eaf8e)
- Add domain of definition validator action ([#193](https://github.com/reearth/reearth-flow/pull/193)) [`11f938`](https://github.com/reearth/reearth-flow/commit/11f938)
- Add coordinate system setter module ([#191](https://github.com/reearth/reearth-flow/pull/191)) [`ae2c4a`](https://github.com/reearth/reearth-flow/commit/ae2c4a)
- Refactor geometry module and add Extruder action ([#190](https://github.com/reearth/reearth-flow/pull/190)) [`53af7b`](https://github.com/reearth/reearth-flow/commit/53af7b)
- Refactor ThreeDimentionBoxReplacer to use iterator and improve error handling ([#189](https://github.com/reearth/reearth-flow/pull/189)) [`5f6989`](https://github.com/reearth/reearth-flow/commit/5f6989)
- Add ThreeDimentionBoxReplacer action ([#186](https://github.com/reearth/reearth-flow/pull/186)) [`7b5dc0`](https://github.com/reearth/reearth-flow/commit/7b5dc0)
- Add domain of definition validator action ([#185](https://github.com/reearth/reearth-flow/pull/185)) [`3e9577`](https://github.com/reearth/reearth-flow/commit/3e9577)
- Add xml_validator example ([#178](https://github.com/reearth/reearth-flow/pull/178)) [`0145ef`](https://github.com/reearth/reearth-flow/commit/0145ef)
- Add xml validator unit test ([#174](https://github.com/reearth/reearth-flow/pull/174)) [`ea20ac`](https://github.com/reearth/reearth-flow/commit/ea20ac)
- Add AttributeLengthCalculator ([#173](https://github.com/reearth/reearth-flow/pull/173)) [`dfcc41`](https://github.com/reearth/reearth-flow/commit/dfcc41)
- Add XmlValidator action in action-universal ([#171](https://github.com/reearth/reearth-flow/pull/171)) [`57f9a8`](https://github.com/reearth/reearth-flow/commit/57f9a8)
- Modify dataframe ([#163](https://github.com/reearth/reearth-flow/pull/163)) [`16211f`](https://github.com/reearth/reearth-flow/commit/16211f)
- Format XML ([#157](https://github.com/reearth/reearth-flow/pull/157)) [`b00860`](https://github.com/reearth/reearth-flow/commit/b00860)
- BulkAttributeRenamer ([#143](https://github.com/reearth/reearth-flow/pull/143)) [`8e65d2`](https://github.com/reearth/reearth-flow/commit/8e65d2)
- Add geometry_2d and geometry_3d modules to the geometry crate ([#148](https://github.com/reearth/reearth-flow/pull/148)) [`9e6bf0`](https://github.com/reearth/reearth-flow/commit/9e6bf0)
- Add geometry crate ([#147](https://github.com/reearth/reearth-flow/pull/147)) [`795638`](https://github.com/reearth/reearth-flow/commit/795638)
- Support ExcelFileWriter action ([#138](https://github.com/reearth/reearth-flow/pull/138)) [`c379fe`](https://github.com/reearth/reearth-flow/commit/c379fe)
- Fix XML parsing and fragmenting issues ([#133](https://github.com/reearth/reearth-flow/pull/133)) [`eba5fe`](https://github.com/reearth/reearth-flow/commit/eba5fe)
- Add XML module and dependencies ([#122](https://github.com/reearth/reearth-flow/pull/122)) [`d57f41`](https://github.com/reearth/reearth-flow/commit/d57f41)
- Add file and str modules to eval-expr engine ([#117](https://github.com/reearth/reearth-flow/pull/117)) [`a15ca6`](https://github.com/reearth/reearth-flow/commit/a15ca6)
- Add regex dependency and new modules for plateau ([#104](https://github.com/reearth/reearth-flow/pull/104)) [`5f4a3b`](https://github.com/reearth/reearth-flow/commit/5f4a3b)
- Refactor EntityTransformer to support multiple transforms ([#103](https://github.com/reearth/reearth-flow/pull/103)) [`e69979`](https://github.com/reearth/reearth-flow/commit/e69979)
- Remove unused modules and dependencies ([#99](https://github.com/reearth/reearth-flow/pull/99)) [`424f21`](https://github.com/reearth/reearth-flow/commit/424f21)
- Add async-recursion dependency ([#96](https://github.com/reearth/reearth-flow/pull/96)) [`faebc6`](https://github.com/reearth/reearth-flow/commit/faebc6)
- Add new modules and dependencies ([#94](https://github.com/reearth/reearth-flow/pull/94)) [`2aafae`](https://github.com/reearth/reearth-flow/commit/2aafae)
- Refactor dependencies and error messages ([#91](https://github.com/reearth/reearth-flow/pull/91)) [`85b04d`](https://github.com/reearth/reearth-flow/commit/85b04d)
- Add dev-dependency rstest and attribute_sorter module ([#90](https://github.com/reearth/reearth-flow/pull/90)) [`ea9b3a`](https://github.com/reearth/reearth-flow/commit/ea9b3a)
- Add RhaiCaller module to action-universal crate ([#89](https://github.com/reearth/reearth-flow/pull/89)) [`641591`](https://github.com/reearth/reearth-flow/commit/641591)
- Refactor modules and dependencies ([#81](https://github.com/reearth/reearth-flow/pull/81)) [`f79dd9`](https://github.com/reearth/reearth-flow/commit/f79dd9)
- Refactor code structure and module imports ([#80](https://github.com/reearth/reearth-flow/pull/80)) [`01363f`](https://github.com/reearth/reearth-flow/commit/01363f)
- Add console module to engine ([#78](https://github.com/reearth/reearth-flow/pull/78)) [`1f4f20`](https://github.com/reearth/reearth-flow/commit/1f4f20)
- Add reearth-flow-macros crate ([#75](https://github.com/reearth/reearth-flow/pull/75)) [`a8335e`](https://github.com/reearth/reearth-flow/commit/a8335e)
- Add XML XPath extractor action ([#74](https://github.com/reearth/reearth-flow/pull/74)) [`4b874e`](https://github.com/reearth/reearth-flow/commit/4b874e)
- Add XML parsing and evaluation functionality ([#73](https://github.com/reearth/reearth-flow/pull/73)) [`62f631`](https://github.com/reearth/reearth-flow/commit/62f631)
- Add zip_extractor module and update dependencies ([#70](https://github.com/reearth/reearth-flow/pull/70)) [`64c9ed`](https://github.com/reearth/reearth-flow/commit/64c9ed)

#### 🔧 Bug Fixes

- Correct Dockerfile to install patchelf alongside python3.11-venv ([#1315](https://github.com/reearth/reearth-flow/pull/1315)) [`5056f2`](https://github.com/reearth/reearth-flow/commit/5056f2)
- Update Dockerfile to install python3.11-venv and streamline pip installation ([#1308](https://github.com/reearth/reearth-flow/pull/1308)) [`3f73c1`](https://github.com/reearth/reearth-flow/commit/3f73c1)
- Create virtual environment for Python and install dependencies ([#1306](https://github.com/reearth/reearth-flow/pull/1306)) [`aacde3`](https://github.com/reearth/reearth-flow/commit/aacde3)
- Add python3.11 and other dependencies to worker to support py2wasm ([#1305](https://github.com/reearth/reearth-flow/pull/1305)) [`a44699`](https://github.com/reearth/reearth-flow/commit/a44699)
- Plateau quality checker ui slightly broken [`1b5cf9`](https://github.com/reearth/reearth-flow/commit/1b5cf9)

#### 🧪 Testing

- AttributeDuplicateFilter ([#144](https://github.com/reearth/reearth-flow/pull/144)) [`82bc78`](https://github.com/reearth/reearth-flow/commit/82bc78)

#### Miscellaneous Tasks

- Support completed status in edge pass through event [FLOW-BE-105] ([#1085](https://github.com/reearth/reearth-flow/pull/1085)) [`ee0445`](https://github.com/reearth/reearth-flow/commit/ee0445)
- Modify README ([#519](https://github.com/reearth/reearth-flow/pull/519)) [`70d627`](https://github.com/reearth/reearth-flow/commit/70d627)
- Remove initialize methods and adjust num_threads in processors ([#511](https://github.com/reearth/reearth-flow/pull/511)) [`4826de`](https://github.com/reearth/reearth-flow/commit/4826de)
- Bump vite in &#x2F;worker&#x2F;tools&#x2F;plateau-gis-quality-checker ([#507](https://github.com/reearth/reearth-flow/pull/507)) [`083111`](https://github.com/reearth/reearth-flow/commit/083111)
- Update Cargo.toml to use workspace dependencies for multiple crates ([#498](https://github.com/reearth/reearth-flow/pull/498)) [`b4ba82`](https://github.com/reearth/reearth-flow/commit/b4ba82)
- Refactor closed curve filter to use &quot;open&quot; port instead of &quot;line&quot; ([#496](https://github.com/reearth/reearth-flow/pull/496)) [`24a805`](https://github.com/reearth/reearth-flow/commit/24a805)
- Update orientation extractor processor ([#493](https://github.com/reearth/reearth-flow/pull/493)) [`7ceef3`](https://github.com/reearth/reearth-flow/commit/7ceef3)
- Refactor action-sink module to use EchoSink and NoopSink ([#491](https://github.com/reearth/reearth-flow/pull/491)) [`79e9ee`](https://github.com/reearth/reearth-flow/commit/79e9ee)
- Add type conversion methods to AttributeValue ([#490](https://github.com/reearth/reearth-flow/pull/490)) [`c27aad`](https://github.com/reearth/reearth-flow/commit/c27aad)
- Update workflow file for quality-check&#x2F;02-bldg ([#488](https://github.com/reearth/reearth-flow/pull/488)) [`a72f57`](https://github.com/reearth/reearth-flow/commit/a72f57)
- Update building usage attribute validation logic ([#485](https://github.com/reearth/reearth-flow/pull/485)) [`ba30fe`](https://github.com/reearth/reearth-flow/commit/ba30fe)
- Remove unused workflow file ([#483](https://github.com/reearth/reearth-flow/pull/483)) [`60a9bd`](https://github.com/reearth/reearth-flow/commit/60a9bd)
- Remove unused workflow files ([#482](https://github.com/reearth/reearth-flow/pull/482)) [`165735`](https://github.com/reearth/reearth-flow/commit/165735)
- Update unmatched xlink detection logic ([#480](https://github.com/reearth/reearth-flow/pull/480)) [`2f5174`](https://github.com/reearth/reearth-flow/commit/2f5174)
- Update version to 0.0.1 and disable prerelease flag in release quality checker workflow ([#478](https://github.com/reearth/reearth-flow/pull/478)) [`305433`](https://github.com/reearth/reearth-flow/commit/305433)
- Update Rust version to 1.81 and dependencies ([#475](https://github.com/reearth/reearth-flow/pull/475)) [`f29f88`](https://github.com/reearth/reearth-flow/commit/f29f88)
- Update reqwest dependency to version 0.12.5 with default features disabled ([#473](https://github.com/reearth/reearth-flow/pull/473)) [`154df0`](https://github.com/reearth/reearth-flow/commit/154df0)
- Update release quality checker workflow ([#471](https://github.com/reearth/reearth-flow/pull/471)) [`99f5b5`](https://github.com/reearth/reearth-flow/commit/99f5b5)
- Update release quality checker workflow and dependencies ([#470](https://github.com/reearth/reearth-flow/pull/470)) [`c8e7ef`](https://github.com/reearth/reearth-flow/commit/c8e7ef)
- Update file paths and names for worker modules ([#460](https://github.com/reearth/reearth-flow/pull/460)) [`c684fa`](https://github.com/reearth/reearth-flow/commit/c684fa)
- Bump worker external libraries version ([#458](https://github.com/reearth/reearth-flow/pull/458)) [`be8c3a`](https://github.com/reearth/reearth-flow/commit/be8c3a)
- Update cargo commands in CI workflow and Makefile ([#457](https://github.com/reearth/reearth-flow/pull/457)) [`5c35fd`](https://github.com/reearth/reearth-flow/commit/5c35fd)
- Update file paths and names for worker modules ([#455](https://github.com/reearth/reearth-flow/pull/455)) [`9d94b4`](https://github.com/reearth/reearth-flow/commit/9d94b4)
- Update Dockerfile and workflow configuration ([#450](https://github.com/reearth/reearth-flow/pull/450)) [`ae97f0`](https://github.com/reearth/reearth-flow/commit/ae97f0)
- Rename TwoDimentionForcer to TwoDimensionForcer ([#449](https://github.com/reearth/reearth-flow/pull/449)) [`b7c5f5`](https://github.com/reearth/reearth-flow/commit/b7c5f5)
- Add Cesium 3D Tiles support to worker tools ([#447](https://github.com/reearth/reearth-flow/pull/447)) [`36da86`](https://github.com/reearth/reearth-flow/commit/36da86)
- Update dependencies and install required tools for CI workflow ([#440](https://github.com/reearth/reearth-flow/pull/440)) [`50b7a5`](https://github.com/reearth/reearth-flow/commit/50b7a5)
- Update geometry.rs and Cargo.toml files ([#434](https://github.com/reearth/reearth-flow/pull/434)) [`9f7231`](https://github.com/reearth/reearth-flow/commit/9f7231)
- Update geometry.rs and Cargo.toml files ([#432](https://github.com/reearth/reearth-flow/pull/432)) [`943759`](https://github.com/reearth/reearth-flow/commit/943759)
- Update attribute module structure and calculationValue handling ([#430](https://github.com/reearth/reearth-flow/pull/430)) [`896054`](https://github.com/reearth/reearth-flow/commit/896054)
- Update taplo dependency and formatting options ([#423](https://github.com/reearth/reearth-flow/pull/423)) [`4fef40`](https://github.com/reearth/reearth-flow/commit/4fef40)
- Add lineString coercer to GeometryCoercer ([#406](https://github.com/reearth/reearth-flow/pull/406)) [`3cec1c`](https://github.com/reearth/reearth-flow/commit/3cec1c)
- Remove typetag.workspace from Cargo.toml files ([#403](https://github.com/reearth/reearth-flow/pull/403)) [`4f4ebc`](https://github.com/reearth/reearth-flow/commit/4f4ebc)
- Add mdbook for worker ([#393](https://github.com/reearth/reearth-flow/pull/393)) [`0c0984`](https://github.com/reearth/reearth-flow/commit/0c0984)
- Add PlanarityFilter, FeatureCounter, HoleCounter, FeatureFilter01, and HoleExtractor actions to quality-check workflow ([#385](https://github.com/reearth/reearth-flow/pull/385)) [`109a43`](https://github.com/reearth/reearth-flow/commit/109a43)
- Update dependencies to use specific git tags ([#382](https://github.com/reearth/reearth-flow/pull/382)) [`cdfd9a`](https://github.com/reearth/reearth-flow/commit/cdfd9a)
- Rename GeometryValue Null to None ([#378](https://github.com/reearth/reearth-flow/pull/378)) [`064d57`](https://github.com/reearth/reearth-flow/commit/064d57)
- Update Dockerfile to improve Docker image build process ([#376](https://github.com/reearth/reearth-flow/pull/376)) [`cb9dc0`](https://github.com/reearth/reearth-flow/commit/cb9dc0)
- Update Dockerfile for worker ([#375](https://github.com/reearth/reearth-flow/pull/375)) [`cfa7a2`](https://github.com/reearth/reearth-flow/commit/cfa7a2)
- Update Rust version to 1.80 ([#374](https://github.com/reearth/reearth-flow/pull/374)) [`a2c754`](https://github.com/reearth/reearth-flow/commit/a2c754)
- Update worker Dockerfile to use --no-install-recommends flag ([#357](https://github.com/reearth/reearth-flow/pull/357)) [`e07584`](https://github.com/reearth/reearth-flow/commit/e07584)
- Add dockerfile and update Rust version to 1.79 ([#353](https://github.com/reearth/reearth-flow/pull/353)) [`4d2398`](https://github.com/reearth/reearth-flow/commit/4d2398)
- Refactor RhaiCaller to handle array values in attribute processing ([#349](https://github.com/reearth/reearth-flow/pull/349)) [`12fbcf`](https://github.com/reearth/reearth-flow/commit/12fbcf)
- Update dependencies for plateau-gis-converter to commit eebdc95e9ee450687b2867216cc9b15a7b244c8e ([#346](https://github.com/reearth/reearth-flow/pull/346)) [`93eed1`](https://github.com/reearth/reearth-flow/commit/93eed1)
- Upgrade async-trait to version 0.1.81 and bytes to version 1.6.1 ([#341](https://github.com/reearth/reearth-flow/pull/341)) [`208483`](https://github.com/reearth/reearth-flow/commit/208483)
- Add to_hash function for generating node IDs in xml.rs ([#332](https://github.com/reearth/reearth-flow/pull/332)) [`98931b`](https://github.com/reearth/reearth-flow/commit/98931b)
- Add attribute reader and update subGraphId in lod_splitter_with_dm.yml ([#331](https://github.com/reearth/reearth-flow/pull/331)) [`f80a30`](https://github.com/reearth/reearth-flow/commit/f80a30)
- Improve coplanarity check in geometry module ([#323](https://github.com/reearth/reearth-flow/pull/323)) [`41ea3f`](https://github.com/reearth/reearth-flow/commit/41ea3f)
- Bump up opendal, serde_with, clap, proc-macro2, and reqwest dependencies ([#309](https://github.com/reearth/reearth-flow/pull/309)) [`ffec08`](https://github.com/reearth/reearth-flow/commit/ffec08)
- Update dependencies in worker crate ([#300](https://github.com/reearth/reearth-flow/pull/300)) [`28d642`](https://github.com/reearth/reearth-flow/commit/28d642)
- Update geometry module to use camel case for port names ([#280](https://github.com/reearth/reearth-flow/pull/280)) [`5090bf`](https://github.com/reearth/reearth-flow/commit/5090bf)
- Add tests for AttributeKeeper and Filter modules ([#274](https://github.com/reearth/reearth-flow/pull/274)) [`325402`](https://github.com/reearth/reearth-flow/commit/325402)
- Update YAML schema references in workflow files ([#271](https://github.com/reearth/reearth-flow/pull/271)) [`601e22`](https://github.com/reearth/reearth-flow/commit/601e22)
- Update Makefile.toml and README.md for cityGmlPath environment variable ([#258](https://github.com/reearth/reearth-flow/pull/258)) [`cc3c91`](https://github.com/reearth/reearth-flow/commit/cc3c91)
- Modify dot command ([#241](https://github.com/reearth/reearth-flow/pull/241)) [`638667`](https://github.com/reearth/reearth-flow/commit/638667)
- Refactor FeatureWriter flush method to convert features into serde_json::Value ([#220](https://github.com/reearth/reearth-flow/pull/220)) [`4f4270`](https://github.com/reearth/reearth-flow/commit/4f4270)
- Update cache directory path in code files ([#219](https://github.com/reearth/reearth-flow/pull/219)) [`500fed`](https://github.com/reearth/reearth-flow/commit/500fed)
- Update SinkNode constructor to include shutdown and runtime parameters ([#213](https://github.com/reearth/reearth-flow/pull/213)) [`be94c5`](https://github.com/reearth/reearth-flow/commit/be94c5)
- Sort actions alphabetically in SchemaCliCommand ([#212](https://github.com/reearth/reearth-flow/pull/212)) [`95b5fb`](https://github.com/reearth/reearth-flow/commit/95b5fb)
- Fix action name mismatch in BuilderDag ([#211](https://github.com/reearth/reearth-flow/pull/211)) [`b14c67`](https://github.com/reearth/reearth-flow/commit/b14c67)
- Remove unused modules and files ([#209](https://github.com/reearth/reearth-flow/pull/209)) [`1b6739`](https://github.com/reearth/reearth-flow/commit/1b6739)
- Add graph module to workflow-runner crate ([#195](https://github.com/reearth/reearth-flow/pull/195)) [`bf6784`](https://github.com/reearth/reearth-flow/commit/bf6784)
- Refactor ThreeDimentionBoxReplacer to use iterator and improve error handling ([#187](https://github.com/reearth/reearth-flow/pull/187)) [`eea79f`](https://github.com/reearth/reearth-flow/commit/eea79f)
- Refactor Feature struct in feature.rs to remove _id field and simplify attribute conversion logic ([#175](https://github.com/reearth/reearth-flow/pull/175)) [`b6fe5d`](https://github.com/reearth/reearth-flow/commit/b6fe5d)
- Rename filename for git attirbute ([#170](https://github.com/reearth/reearth-flow/pull/170)) [`50854b`](https://github.com/reearth/reearth-flow/commit/50854b)
- Add uuid crate as a dependency in Cargo.lock, logger.rs, and Cargo.toml ([#169](https://github.com/reearth/reearth-flow/pull/169)) [`97487b`](https://github.com/reearth/reearth-flow/commit/97487b)
- Refactor file paths and module names for entity-related code to feature-related code in worker crate ([#165](https://github.com/reearth/reearth-flow/pull/165)) [`de4ef2`](https://github.com/reearth/reearth-flow/commit/de4ef2)
- Refactor file paths and module names for entity-related code to feature-related code ([#164](https://github.com/reearth/reearth-flow/pull/164)) [`9d9b53`](https://github.com/reearth/reearth-flow/commit/9d9b53)
- Refactor entity-related modules to feature-related modules ([#162](https://github.com/reearth/reearth-flow/pull/162)) [`e64e65`](https://github.com/reearth/reearth-flow/commit/e64e65)
- Refactor geometry crate and update dependencies ([#159](https://github.com/reearth/reearth-flow/pull/159)) [`dda62d`](https://github.com/reearth/reearth-flow/commit/dda62d)
- Refactor action context ([#158](https://github.com/reearth/reearth-flow/pull/158)) [`c7866c`](https://github.com/reearth/reearth-flow/commit/c7866c)
- Refactor XML fragmenter to improve performance and reduce duplicate XML generation ([#156](https://github.com/reearth/reearth-flow/pull/156)) [`8b79a1`](https://github.com/reearth/reearth-flow/commit/8b79a1)
- Update dependencies in worker crate ([#155](https://github.com/reearth/reearth-flow/pull/155)) [`713db7`](https://github.com/reearth/reearth-flow/commit/713db7)
- Refactor XML formatting functions in worker crate ([#154](https://github.com/reearth/reearth-flow/pull/154)) [`45513d`](https://github.com/reearth/reearth-flow/commit/45513d)
- Refactor dictionaries_initiator.rs and runner.rs files ([#153](https://github.com/reearth/reearth-flow/pull/153)) [`123b8a`](https://github.com/reearth/reearth-flow/commit/123b8a)
- Update dependencies in worker crate ([#151](https://github.com/reearth/reearth-flow/pull/151)) [`e1e6b6`](https://github.com/reearth/reearth-flow/commit/e1e6b6)
- Refactor XML formatting functions in worker crate ([#150](https://github.com/reearth/reearth-flow/pull/150)) [`473b07`](https://github.com/reearth/reearth-flow/commit/473b07)
- Update nusamai-geometry dependency to v0.0.0-alpha.16 ([#149](https://github.com/reearth/reearth-flow/pull/149)) [`3e67c8`](https://github.com/reearth/reearth-flow/commit/3e67c8)
- Add once_cell and regex dependencies to worker crate ([#145](https://github.com/reearth/reearth-flow/pull/145)) [`4d9171`](https://github.com/reearth/reearth-flow/commit/4d9171)
- Add storage_sync module to storage crate ([#142](https://github.com/reearth/reearth-flow/pull/142)) [`9b270c`](https://github.com/reearth/reearth-flow/commit/9b270c)
- Fix XML parsing and fragmenting issues in worker module ([#140](https://github.com/reearth/reearth-flow/pull/140)) [`638dea`](https://github.com/reearth/reearth-flow/commit/638dea)
- Add reearth-flow-xml crate and implement new methods in the Element trait ([#130](https://github.com/reearth/reearth-flow/pull/130)) [`9fa0b0`](https://github.com/reearth/reearth-flow/commit/9fa0b0)
- Update XML crate dependencies and handle parsing errors ([#125](https://github.com/reearth/reearth-flow/pull/125)) [`d36637`](https://github.com/reearth/reearth-flow/commit/d36637)
- Refactor action value ([#120](https://github.com/reearth/reearth-flow/pull/120)) [`21f088`](https://github.com/reearth/reearth-flow/commit/21f088)
- Update examples runner ([#116](https://github.com/reearth/reearth-flow/pull/116)) [`1b5921`](https://github.com/reearth/reearth-flow/commit/1b5921)
- Update XMLAttributeExtractor serde name and cityGmlPath URL ([#115](https://github.com/reearth/reearth-flow/pull/115)) [`b2718e`](https://github.com/reearth/reearth-flow/commit/b2718e)
- Add directories.workspace and remove tempfile.workspace ([#112](https://github.com/reearth/reearth-flow/pull/112)) [`ceb92c`](https://github.com/reearth/reearth-flow/commit/ceb92c)
- Add example task to Makefile.toml ([#113](https://github.com/reearth/reearth-flow/pull/113)) [`fc5877`](https://github.com/reearth/reearth-flow/commit/fc5877)
- Fix directory creation bug and update file paths ([#111](https://github.com/reearth/reearth-flow/pull/111)) [`93f3c4`](https://github.com/reearth/reearth-flow/commit/93f3c4)
- Update dependencies and add new YAML file ([#110](https://github.com/reearth/reearth-flow/pull/110)) [`7cb92c`](https://github.com/reearth/reearth-flow/commit/7cb92c)
- Bump Rust version to 1.77 ([#108](https://github.com/reearth/reearth-flow/pull/108)) [`fa9071`](https://github.com/reearth/reearth-flow/commit/fa9071)
- Refactor DataframeTransformer to support additional operations ([#107](https://github.com/reearth/reearth-flow/pull/107)) [`1ac347`](https://github.com/reearth/reearth-flow/commit/1ac347)
- Refactor XML-related modules and update dependencies ([#106](https://github.com/reearth/reearth-flow/pull/106)) [`623999`](https://github.com/reearth/reearth-flow/commit/623999)
- Update module visibility ([#105](https://github.com/reearth/reearth-flow/pull/105)) [`b662e3`](https://github.com/reearth/reearth-flow/commit/b662e3)
- Refactor workflow execution and add plateau runner example ([#100](https://github.com/reearth/reearth-flow/pull/100)) [`87a3bb`](https://github.com/reearth/reearth-flow/commit/87a3bb)
- Remove unused modules and refactor imports ([#101](https://github.com/reearth/reearth-flow/pull/101)) [`e98c61`](https://github.com/reearth/reearth-flow/commit/e98c61)
- Update dependencies in Cargo.toml and remove unused imports ([#95](https://github.com/reearth/reearth-flow/pull/95)) [`8941f5`](https://github.com/reearth/reearth-flow/commit/8941f5)
- Update dependencies and refactor ActionRunner ([#87](https://github.com/reearth/reearth-flow/pull/87)) [`1f91d8`](https://github.com/reearth/reearth-flow/commit/1f91d8)
- Update serde names in action-universal crate ([#86](https://github.com/reearth/reearth-flow/pull/86)) [`b6532c`](https://github.com/reearth/reearth-flow/commit/b6532c)
- Update dependencies and workspace configuration ([#85](https://github.com/reearth/reearth-flow/pull/85)) [`a04e0d`](https://github.com/reearth/reearth-flow/commit/a04e0d)
- Refactor action runners ([#79](https://github.com/reearth/reearth-flow/pull/79)) [`a91f98`](https://github.com/reearth/reearth-flow/commit/a91f98)
- Update libxml2 installation instructions ([#76](https://github.com/reearth/reearth-flow/pull/76)) [`881b00`](https://github.com/reearth/reearth-flow/commit/881b00)

### workflow

#### 🚀 Features

- Update directory structure ([#520](https://github.com/reearth/reearth-flow/pull/520)) [`3a9388`](https://github.com/reearth/reearth-flow/commit/3a9388)

#### 🔧 Bug Fixes

- Update build path for API to use correct command ([#1302](https://github.com/reearth/reearth-flow/pull/1302)) [`fbf154`](https://github.com/reearth/reearth-flow/commit/fbf154)

### ws

#### 🚀 Features

- Manually save data to GCS when getting the latest[FLOW-BE-111] ([#1104](https://github.com/reearth/reearth-flow/pull/1104)) [`a5ce9c`](https://github.com/reearth/reearth-flow/commit/a5ce9c)

#### 🔧 Bug Fixes

- Fix Redis Lua script not supporting block[FLOW-BE-107] ([#1116](https://github.com/reearth/reearth-flow/pull/1116)) [`de349e`](https://github.com/reearth/reearth-flow/commit/de349e)
- Optimize save logic and improve history API[FLOW-BE-107] ([#1099](https://github.com/reearth/reearth-flow/pull/1099)) [`5b5e8b`](https://github.com/reearth/reearth-flow/commit/5b5e8b)

### 

#### 🚀 Features

- Implement release workflow with semantic versioning [`c84e68`](https://github.com/reearth/reearth-flow/commit/c84e68)
- Add cerbos workflow [FLOW-BE-34] ([#950](https://github.com/reearth/reearth-flow/pull/950)) [`b3cbab`](https://github.com/reearth/reearth-flow/commit/b3cbab)
- Add description to deployment dialog ([#597](https://github.com/reearth/reearth-flow/pull/597)) [`b180e8`](https://github.com/reearth/reearth-flow/commit/b180e8)
- Create deployment ([#512](https://github.com/reearth/reearth-flow/pull/512)) [`005f30`](https://github.com/reearth/reearth-flow/commit/005f30)
- Add error handling for room not found and join error in WebSocket module ([#462](https://github.com/reearth/reearth-flow/pull/462)) [`bb1f3b`](https://github.com/reearth/reearth-flow/commit/bb1f3b)
- Add environment variable for cityGmlPath in worker README ([#257](https://github.com/reearth/reearth-flow/pull/257)) [`d9ac07`](https://github.com/reearth/reearth-flow/commit/d9ac07)
- Add reearth-flow-runtime dependency and Router struct ([#205](https://github.com/reearth/reearth-flow/pull/205)) [`460b24`](https://github.com/reearth/reearth-flow/commit/460b24)
- Modify module names for entity-related code to feature-related code in worker crate ([#168](https://github.com/reearth/reearth-flow/pull/168)) [`a04299`](https://github.com/reearth/reearth-flow/commit/a04299)
- Async trait naming in action module ([#137](https://github.com/reearth/reearth-flow/pull/137)) [`f94948`](https://github.com/reearth/reearth-flow/commit/f94948)
- Add uuid crate and implement par_map function ([#135](https://github.com/reearth/reearth-flow/pull/135)) [`971c7f`](https://github.com/reearth/reearth-flow/commit/971c7f)
- Add JSON support to file reader ([#132](https://github.com/reearth/reearth-flow/pull/132)) [`74671c`](https://github.com/reearth/reearth-flow/commit/74671c)
- Add new test files and update dependencies ([#119](https://github.com/reearth/reearth-flow/pull/119)) [`2baa73`](https://github.com/reearth/reearth-flow/commit/2baa73)
- Add sha2 crate and XmlFragmenter module ([#109](https://github.com/reearth/reearth-flow/pull/109)) [`93eab3`](https://github.com/reearth/reearth-flow/commit/93eab3)
- Add once_cell crate and make some code improvements ([#102](https://github.com/reearth/reearth-flow/pull/102)) [`3525bd`](https://github.com/reearth/reearth-flow/commit/3525bd)
- Add UdxFolderExtractor module and dependencies ([#97](https://github.com/reearth/reearth-flow/pull/97)) [`05c15a`](https://github.com/reearth/reearth-flow/commit/05c15a)
- Add dot command to CLI ([#92](https://github.com/reearth/reearth-flow/pull/92)) [`6cd517`](https://github.com/reearth/reearth-flow/commit/6cd517)
- Update dependencies and add collection module ([#83](https://github.com/reearth/reearth-flow/pull/83)) [`cedd3d`](https://github.com/reearth/reearth-flow/commit/cedd3d)
- Update dependencies and fix code issues ([#77](https://github.com/reearth/reearth-flow/pull/77)) [`ce795c`](https://github.com/reearth/reearth-flow/commit/ce795c)
- Update dependencies and add telemetry support ([#66](https://github.com/reearth/reearth-flow/pull/66)) [`1fcb2e`](https://github.com/reearth/reearth-flow/commit/1fcb2e)
- Add reearth-flow-action-log.workspace dependency ([#56](https://github.com/reearth/reearth-flow/pull/56)) [`cf3379`](https://github.com/reearth/reearth-flow/commit/cf3379)
- Refactor state crate and add dependencies ([#49](https://github.com/reearth/reearth-flow/pull/49)) [`1279ed`](https://github.com/reearth/reearth-flow/commit/1279ed)
- Update dependencies and add new state crate ([#48](https://github.com/reearth/reearth-flow/pull/48)) [`281df5`](https://github.com/reearth/reearth-flow/commit/281df5)
- Refactor storage module and update dependencies ([#47](https://github.com/reearth/reearth-flow/pull/47)) [`dc3bac`](https://github.com/reearth/reearth-flow/commit/dc3bac)
- Add dataframeTransformer action implementation ([#43](https://github.com/reearth/reearth-flow/pull/43)) [`b1ad04`](https://github.com/reearth/reearth-flow/commit/b1ad04)
- Add entity_transformer module and support for TSV format in file_reader and file_writer ([#42](https://github.com/reearth/reearth-flow/pull/42)) [`d7bc04`](https://github.com/reearth/reearth-flow/commit/d7bc04)
- Add color module and colorsys dependency ([#41](https://github.com/reearth/reearth-flow/pull/41)) [`16417d`](https://github.com/reearth/reearth-flow/commit/16417d)
- Add serde module and reearth-flow-common dependency ([#40](https://github.com/reearth/reearth-flow/pull/40)) [`8930d4`](https://github.com/reearth/reearth-flow/commit/8930d4)
- Add rayon crate and use parallel processing for attribute filtering ([#38](https://github.com/reearth/reearth-flow/pull/38)) [`f7f1e0`](https://github.com/reearth/reearth-flow/commit/f7f1e0)
- Add attributeAggregator action and implement partial ordering for ActionValue ([#36](https://github.com/reearth/reearth-flow/pull/36)) [`a2b216`](https://github.com/reearth/reearth-flow/commit/a2b216)
- Add attribute_manager module and update dependencies ([#33](https://github.com/reearth/reearth-flow/pull/33)) [`8d809c`](https://github.com/reearth/reearth-flow/commit/8d809c)
- Add attributeMerger action implementation ([#29](https://github.com/reearth/reearth-flow/pull/29)) [`61e20e`](https://github.com/reearth/reearth-flow/commit/61e20e)
- Add dependencies and modules, update scope ([#28](https://github.com/reearth/reearth-flow/pull/28)) [`fe317b`](https://github.com/reearth/reearth-flow/commit/fe317b)
- Add eval-expr module and dependencies ([#27](https://github.com/reearth/reearth-flow/pull/27)) [`252644`](https://github.com/reearth/reearth-flow/commit/252644)
- Add offset option to CsvPropertySchema ([#25](https://github.com/reearth/reearth-flow/pull/25)) [`402ac7`](https://github.com/reearth/reearth-flow/commit/402ac7)
- Add HTTP protocol support to URI enum and resolve_operator function ([#24](https://github.com/reearth/reearth-flow/pull/24)) [`bdbf1c`](https://github.com/reearth/reearth-flow/commit/bdbf1c)
- Modify file reader module ([#23](https://github.com/reearth/reearth-flow/pull/23)) [`1e6a1e`](https://github.com/reearth/reearth-flow/commit/1e6a1e)
- Add cli crate ([#19](https://github.com/reearth/reearth-flow/pull/19)) [`54dc6c`](https://github.com/reearth/reearth-flow/commit/54dc6c)
- Add feature_writer module and implement featureWriter action ([#16](https://github.com/reearth/reearth-flow/pull/16)) [`ef3b85`](https://github.com/reearth/reearth-flow/commit/ef3b85)
- Add attributeKeeper action and implement its functionality ([#15](https://github.com/reearth/reearth-flow/pull/15)) [`1ab358`](https://github.com/reearth/reearth-flow/commit/1ab358)
- Modify feature reader module ([#14](https://github.com/reearth/reearth-flow/pull/14)) [`e5ee02`](https://github.com/reearth/reearth-flow/commit/e5ee02)
- Modify dag module ([#13](https://github.com/reearth/reearth-flow/pull/13)) [`c2ddc2`](https://github.com/reearth/reearth-flow/commit/c2ddc2)
- Add action and job modules ([#12](https://github.com/reearth/reearth-flow/pull/12)) [`cae0bf`](https://github.com/reearth/reearth-flow/commit/cae0bf)
- Add execute graph for workflow-runner crate ([#11](https://github.com/reearth/reearth-flow/pull/11)) [`ebab9f`](https://github.com/reearth/reearth-flow/commit/ebab9f)
- Modify list function for storage ([#8](https://github.com/reearth/reearth-flow/pull/8)) [`f3be85`](https://github.com/reearth/reearth-flow/commit/f3be85)
- Add storage crate ([#7](https://github.com/reearth/reearth-flow/pull/7)) [`6eabbe`](https://github.com/reearth/reearth-flow/commit/6eabbe)
- Add workflow-related type definitions ([#5](https://github.com/reearth/reearth-flow/pull/5)) [`5189d7`](https://github.com/reearth/reearth-flow/commit/5189d7)
- Add logging crate ([#3](https://github.com/reearth/reearth-flow/pull/3)) [`6146d0`](https://github.com/reearth/reearth-flow/commit/6146d0)

#### 🔧 Bug Fixes

- Call build_release workflow from release workflow [`086dee`](https://github.com/reearth/reearth-flow/commit/086dee)
- CODEOWNERS syntax for server&#x2F;api directory [`4da1d9`](https://github.com/reearth/reearth-flow/commit/4da1d9)
- Websocket auth error ([#1481](https://github.com/reearth/reearth-flow/pull/1481)) [`f2b96c`](https://github.com/reearth/reearth-flow/commit/f2b96c)
- Add Upload policies to GAR workflow [FLOW-BE-81] ([#1023](https://github.com/reearth/reearth-flow/pull/1023)) [`565ed5`](https://github.com/reearth/reearth-flow/commit/565ed5)
- Update policies workflow [FLOW-BE-52] ([#952](https://github.com/reearth/reearth-flow/pull/952)) [`6e5925`](https://github.com/reearth/reearth-flow/commit/6e5925)
- Ui docker nginx config ([#538](https://github.com/reearth/reearth-flow/pull/538)) [`3cb993`](https://github.com/reearth/reearth-flow/commit/3cb993)

#### 📖 Documentation

- Add release guide for Re:Earth Flow [`4b3062`](https://github.com/reearth/reearth-flow/commit/4b3062)
- Add comprehensive CLAUDE.md documentation for monorepo ([#1245](https://github.com/reearth/reearth-flow/pull/1245)) [`de993d`](https://github.com/reearth/reearth-flow/commit/de993d)

#### ✨ Refactor

- Remove hasReader prop and related logic across components ([#1288](https://github.com/reearth/reearth-flow/pull/1288)) [`6c7bdf`](https://github.com/reearth/reearth-flow/commit/6c7bdf)

#### Miscellaneous Tasks

- Delete CHANGELOG.md [`579a54`](https://github.com/reearth/reearth-flow/commit/579a54)
- Modify CODEOWNERS for &#x2F;server&#x2F;api&#x2F; ownership [`3772b8`](https://github.com/reearth/reearth-flow/commit/3772b8)
- Update CODEOWNERS ([#1600](https://github.com/reearth/reearth-flow/pull/1600)) [`52d932`](https://github.com/reearth/reearth-flow/commit/52d932)
- Delete target&#x2F;rust-analyzer&#x2F;flycheck0 directory [`5e9de7`](https://github.com/reearth/reearth-flow/commit/5e9de7)
- Update CODEOWNERS ([#1195](https://github.com/reearth/reearth-flow/pull/1195)) [`fafbad`](https://github.com/reearth/reearth-flow/commit/fafbad)
- Update labeler.yml ([#1077](https://github.com/reearth/reearth-flow/pull/1077)) [`4b1097`](https://github.com/reearth/reearth-flow/commit/4b1097)
- Add indexmap support in various modules and remove unnecessary print statements ([#1071](https://github.com/reearth/reearth-flow/pull/1071)) [`82bec5`](https://github.com/reearth/reearth-flow/commit/82bec5)
- Update CODEOWNERS [`9d072a`](https://github.com/reearth/reearth-flow/commit/9d072a)
- Add deploy cerbos to the update policy files workflow-2 ([#982](https://github.com/reearth/reearth-flow/pull/982)) [`ba808d`](https://github.com/reearth/reearth-flow/commit/ba808d)
- Add deploy cerbos to the update policy files workflow ([#981](https://github.com/reearth/reearth-flow/pull/981)) [`8e8708`](https://github.com/reearth/reearth-flow/commit/8e8708)
- Fix-add-migration-to-AddUserMember-interactor [FLOW-BE-62] ([#979](https://github.com/reearth/reearth-flow/pull/979)) [`39a67a`](https://github.com/reearth/reearth-flow/commit/39a67a)
- Update CODEOWNERS [`af5074`](https://github.com/reearth/reearth-flow/commit/af5074)
- Add codecov.yml file with coverage and comment configurations ([#399](https://github.com/reearth/reearth-flow/pull/399)) [`392050`](https://github.com/reearth/reearth-flow/commit/392050)
- Update docker dependencies ([#398](https://github.com/reearth/reearth-flow/pull/398)) [`0285af`](https://github.com/reearth/reearth-flow/commit/0285af)
- Rename dockerfile ([#354](https://github.com/reearth/reearth-flow/pull/354)) [`f3ffb6`](https://github.com/reearth/reearth-flow/commit/f3ffb6)
- Update docker dependencies ([#305](https://github.com/reearth/reearth-flow/pull/305)) [`c27b5d`](https://github.com/reearth/reearth-flow/commit/c27b5d)
- Rename crates-ci.yml to ci_worker.yml and update paths in workflows ([#287](https://github.com/reearth/reearth-flow/pull/287)) [`eb7742`](https://github.com/reearth/reearth-flow/commit/eb7742)
- Add .coderabbit.yaml configuration file ([#269](https://github.com/reearth/reearth-flow/pull/269)) [`06a700`](https://github.com/reearth/reearth-flow/commit/06a700)
- Update otel&#x2F;opentelemetry-collector docker tag to v0.101.0 ([#230](https://github.com/reearth/reearth-flow/pull/230)) [`0b4842`](https://github.com/reearth/reearth-flow/commit/0b4842)
- Update cargo dependencies ([#228](https://github.com/reearth/reearth-flow/pull/228)) [`141c33`](https://github.com/reearth/reearth-flow/commit/141c33)
- Remove .vscode config ([#204](https://github.com/reearth/reearth-flow/pull/204)) [`111b82`](https://github.com/reearth/reearth-flow/commit/111b82)
- Update cargo dependencies ([#176](https://github.com/reearth/reearth-flow/pull/176)) [`9be821`](https://github.com/reearth/reearth-flow/commit/9be821)
- Update docker dependencies ([#177](https://github.com/reearth/reearth-flow/pull/177)) [`698c80`](https://github.com/reearth/reearth-flow/commit/698c80)
- Update cargo dependencies ([#128](https://github.com/reearth/reearth-flow/pull/128)) [`3acc84`](https://github.com/reearth/reearth-flow/commit/3acc84)
- Update docker dependencies ([#129](https://github.com/reearth/reearth-flow/pull/129)) [`34015c`](https://github.com/reearth/reearth-flow/commit/34015c)
- Update dependencies and setup logging and tracing ([#118](https://github.com/reearth/reearth-flow/pull/118)) [`3dd3e6`](https://github.com/reearth/reearth-flow/commit/3dd3e6)
- Refactor file path extraction and update dependencies ([#98](https://github.com/reearth/reearth-flow/pull/98)) [`b7ea7b`](https://github.com/reearth/reearth-flow/commit/b7ea7b)
- Add action method to Node struct and implement From trait for NodeType ([#93](https://github.com/reearth/reearth-flow/pull/93)) [`6b0c01`](https://github.com/reearth/reearth-flow/commit/6b0c01)
- Update rust crate clap to 4.5.2 ([#69](https://github.com/reearth/reearth-flow/pull/69)) [`606af6`](https://github.com/reearth/reearth-flow/commit/606af6)
- Add span function to action-log crate ([#84](https://github.com/reearth/reearth-flow/pull/84)) [`3952ec`](https://github.com/reearth/reearth-flow/commit/3952ec)
- Add property_schema macro to convert NodeProperty to PropertySchema ([#72](https://github.com/reearth/reearth-flow/pull/72)) [`c6f469`](https://github.com/reearth/reearth-flow/commit/c6f469)
- Refactor code structure and add missing error module ([#71](https://github.com/reearth/reearth-flow/pull/71)) [`025807`](https://github.com/reearth/reearth-flow/commit/025807)
- Remove dependabot.yml and add renovate.json ([#67](https://github.com/reearth/reearth-flow/pull/67)) [`bd456d`](https://github.com/reearth/reearth-flow/commit/bd456d)
- Update README.md [`755b7a`](https://github.com/reearth/reearth-flow/commit/755b7a)
- Basic setup for flow&#x2F;ui ([#63](https://github.com/reearth/reearth-flow/pull/63)) [`6efd82`](https://github.com/reearth/reearth-flow/commit/6efd82)
- Update dependabot.yml to change package directory to &#x2F;worker ([#65](https://github.com/reearth/reearth-flow/pull/65)) [`ccea3c`](https://github.com/reearth/reearth-flow/commit/ccea3c)
- Modify directory structure ([#64](https://github.com/reearth/reearth-flow/pull/64)) [`b21bbe`](https://github.com/reearth/reearth-flow/commit/b21bbe)
- Rename github actions workflow ([#62](https://github.com/reearth/reearth-flow/pull/62)) [`073d08`](https://github.com/reearth/reearth-flow/commit/073d08)
- Refactor action logging macros ([#61](https://github.com/reearth/reearth-flow/pull/61)) [`c0c5e6`](https://github.com/reearth/reearth-flow/commit/c0c5e6)
- Refactor attribute_keeper to filter out unwanted attributes ([#60](https://github.com/reearth/reearth-flow/pull/60)) [`55707f`](https://github.com/reearth/reearth-flow/commit/55707f)
- Add tracing dependency and update action logging ([#57](https://github.com/reearth/reearth-flow/pull/57)) [`c68e5d`](https://github.com/reearth/reearth-flow/commit/c68e5d)
- Refactor save method to convert ActionDataframe to HashMap ([#53](https://github.com/reearth/reearth-flow/pull/53)) [`b861db`](https://github.com/reearth/reearth-flow/commit/b861db)
- Update dependabot configuration ([#51](https://github.com/reearth/reearth-flow/pull/51)) [`a72728`](https://github.com/reearth/reearth-flow/commit/a72728)
- Add dependabot configuration file ([#44](https://github.com/reearth/reearth-flow/pull/44)) [`270f55`](https://github.com/reearth/reearth-flow/commit/270f55)
- Refactor attribute filtering and renaming logic ([#39](https://github.com/reearth/reearth-flow/pull/39)) [`1cae37`](https://github.com/reearth/reearth-flow/commit/1cae37)
- Refactor join logic in attribute_merger ([#37](https://github.com/reearth/reearth-flow/pull/37)) [`e9d7c3`](https://github.com/reearth/reearth-flow/commit/e9d7c3)
- Modify file_reader module imports ([#35](https://github.com/reearth/reearth-flow/pull/35)) [`aed2cb`](https://github.com/reearth/reearth-flow/commit/aed2cb)
- Refactor attribute filtering and attribute manager ([#34](https://github.com/reearth/reearth-flow/pull/34)) [`d9f8f8`](https://github.com/reearth/reearth-flow/commit/d9f8f8)
- Bump dependencies versions ([#32](https://github.com/reearth/reearth-flow/pull/32)) [`31913b`](https://github.com/reearth/reearth-flow/commit/31913b)
- Refactor expression engine cloning in execution_dag ([#30](https://github.com/reearth/reearth-flow/pull/30)) [`5bd92b`](https://github.com/reearth/reearth-flow/commit/5bd92b)
- Modify logging statements to use debug level ([#26](https://github.com/reearth/reearth-flow/pull/26)) [`90b26e`](https://github.com/reearth/reearth-flow/commit/90b26e)
- Refactor file reader and writer ([#22](https://github.com/reearth/reearth-flow/pull/22)) [`1e89c5`](https://github.com/reearth/reearth-flow/commit/1e89c5)
- Update optimization level in Cargo.toml ([#21](https://github.com/reearth/reearth-flow/pull/21)) [`8bc8ff`](https://github.com/reearth/reearth-flow/commit/8bc8ff)
- Add logging statements to action modules ([#20](https://github.com/reearth/reearth-flow/pull/20)) [`b454c4`](https://github.com/reearth/reearth-flow/commit/b454c4)
- Bump cargo crates ([#10](https://github.com/reearth/reearth-flow/pull/10)) [`6847fb`](https://github.com/reearth/reearth-flow/commit/6847fb)
- Modify crate name for logging crate ([#6](https://github.com/reearth/reearth-flow/pull/6)) [`c2a9df`](https://github.com/reearth/reearth-flow/commit/c2a9df)
- Add cargo deny and cargo update workflow ([#4](https://github.com/reearth/reearth-flow/pull/4)) [`ba0527`](https://github.com/reearth/reearth-flow/commit/ba0527)
- Modify makefile for cargo make ([#2](https://github.com/reearth/reearth-flow/pull/2)) [`f0d0ca`](https://github.com/reearth/reearth-flow/commit/f0d0ca)
- Modify README ([#1](https://github.com/reearth/reearth-flow/pull/1)) [`0f78b1`](https://github.com/reearth/reearth-flow/commit/0f78b1)

#### 

- Remove the reader intermediate data toggle ([#1604](https://github.com/reearth/reearth-flow/pull/1604)) [`22661a`](https://github.com/reearth/reearth-flow/commit/22661a)
- Fix workflow tests ([#1529](https://github.com/reearth/reearth-flow/pull/1529)) [`5b3ff8`](https://github.com/reearth/reearth-flow/commit/5b3ff8)
- Replace user management for the DeleteMe ([#1440](https://github.com/reearth/reearth-flow/pull/1440)) [`2c2122`](https://github.com/reearth/reearth-flow/commit/2c2122)
- Replace user management for the RemoveMyAuth ([#1433](https://github.com/reearth/reearth-flow/pull/1433)) [`d6efa6`](https://github.com/reearth/reearth-flow/commit/d6efa6)
- Add logs for job status unrelible ([#1410](https://github.com/reearth/reearth-flow/pull/1410)) [`a00892`](https://github.com/reearth/reearth-flow/commit/a00892)
- Add logs for job status unrelible ([#1406](https://github.com/reearth/reearth-flow/pull/1406)) [`43fcf4`](https://github.com/reearth/reearth-flow/commit/43fcf4)
- Replace user management for the RemoveMemberFromWorkspace ([#1389](https://github.com/reearth/reearth-flow/pull/1389)) [`3db0cd`](https://github.com/reearth/reearth-flow/commit/3db0cd)
- Replace user management for the UpdateMemberOfWorkspace ([#1387](https://github.com/reearth/reearth-flow/pull/1387)) [`307406`](https://github.com/reearth/reearth-flow/commit/307406)
- Replace user management for the AddMemberToWorkspace ([#1382](https://github.com/reearth/reearth-flow/pull/1382)) [`1315ad`](https://github.com/reearth/reearth-flow/commit/1315ad)
- Replace user management for the DeleteWorkspace ([#1374](https://github.com/reearth/reearth-flow/pull/1374)) [`9c0ca8`](https://github.com/reearth/reearth-flow/commit/9c0ca8)
- Replace user management for the UpdateWorkspace ([#1369](https://github.com/reearth/reearth-flow/pull/1369)) [`3d12a8`](https://github.com/reearth/reearth-flow/commit/3d12a8)
- Replace user management for the CreateWorkspace ([#1366](https://github.com/reearth/reearth-flow/pull/1366)) [`bf6e18`](https://github.com/reearth/reearth-flow/commit/bf6e18)
- Replace user management for the UpdateMe ([#1363](https://github.com/reearth/reearth-flow/pull/1363)) [`30e8e1`](https://github.com/reearth/reearth-flow/commit/30e8e1)
- Replace user management for the SerchUser ([#1357](https://github.com/reearth/reearth-flow/pull/1357)) [`22a604`](https://github.com/reearth/reearth-flow/commit/22a604)
- Replace user management for the GetWorkspaces ([#1350](https://github.com/reearth/reearth-flow/pull/1350)) [`e925d0`](https://github.com/reearth/reearth-flow/commit/e925d0)
- Update config.go ([#1314](https://github.com/reearth/reearth-flow/pull/1314)) [`a890cf`](https://github.com/reearth/reearth-flow/commit/a890cf)
- Delete flow bin file ([#1285](https://github.com/reearth/reearth-flow/pull/1285)) [`0b97df`](https://github.com/reearth/reearth-flow/commit/0b97df)
- Update README.md [`73c14a`](https://github.com/reearth/reearth-flow/commit/73c14a)
- Add claude.md ([#1262](https://github.com/reearth/reearth-flow/pull/1262)) [`fcc3aa`](https://github.com/reearth/reearth-flow/commit/fcc3aa)
- Add workerLogsURL field to Job and related functions ([#1100](https://github.com/reearth/reearth-flow/pull/1100)) [`de0da5`](https://github.com/reearth/reearth-flow/commit/de0da5)
- Remove cleanup call from success case in command.rs ([#1045](https://github.com/reearth/reearth-flow/pull/1045)) [`a7321f`](https://github.com/reearth/reearth-flow/commit/a7321f)
- Add Upload policies to GAR ([#1017](https://github.com/reearth/reearth-flow/pull/1017)) [`feecce`](https://github.com/reearth/reearth-flow/commit/feecce)
- Changes ([#1014](https://github.com/reearth/reearth-flow/pull/1014)) [`289d50`](https://github.com/reearth/reearth-flow/commit/289d50)
- Fix ([#1009](https://github.com/reearth/reearth-flow/pull/1009)) [`4dcba3`](https://github.com/reearth/reearth-flow/commit/4dcba3)
- Hide file upload from project-based deployments ([#969](https://github.com/reearth/reearth-flow/pull/969)) [`b6f023`](https://github.com/reearth/reearth-flow/commit/b6f023)
- Add default role to all action ([#956](https://github.com/reearth/reearth-flow/pull/956)) [`159310`](https://github.com/reearth/reearth-flow/commit/159310)
- Update subscriber configurations to use new environment variables ([#943](https://github.com/reearth/reearth-flow/pull/943)) [`c91682`](https://github.com/reearth/reearth-flow/commit/c91682)
- Fix node deletion ([#892](https://github.com/reearth/reearth-flow/pull/892)) [`fdf9e8`](https://github.com/reearth/reearth-flow/commit/fdf9e8)
- Split loading in to skeleton and splashscreen ([#887](https://github.com/reearth/reearth-flow/pull/887)) [`074088`](https://github.com/reearth/reearth-flow/commit/074088)
- Solely use insert instead of push ([#829](https://github.com/reearth/reearth-flow/pull/829)) [`e87c8b`](https://github.com/reearth/reearth-flow/commit/e87c8b)
- Yaml -&gt; json for engine workflow ([#749](https://github.com/reearth/reearth-flow/pull/749)) [`664f64`](https://github.com/reearth/reearth-flow/commit/664f64)
- Fix selection issue around batching ([#717](https://github.com/reearth/reearth-flow/pull/717)) [`0c0434`](https://github.com/reearth/reearth-flow/commit/0c0434)
- Yaml-&gt;yml ([#712](https://github.com/reearth/reearth-flow/pull/712)) [`a365ce`](https://github.com/reearth/reearth-flow/commit/a365ce)
- Fix batch nodes ([#685](https://github.com/reearth/reearth-flow/pull/685)) [`6aabb2`](https://github.com/reearth/reearth-flow/commit/6aabb2)
- Add lang to user&#x2F;me ([#670](https://github.com/reearth/reearth-flow/pull/670)) [`0c3ea1`](https://github.com/reearth/reearth-flow/commit/0c3ea1)
- &quot;fix(ui): make roomId unique&quot; [`fdc44c`](https://github.com/reearth/reearth-flow/commit/fdc44c)
- Fix ([#613](https://github.com/reearth/reearth-flow/pull/613)) [`de4f38`](https://github.com/reearth/reearth-flow/commit/de4f38)
- Add deployment to project ([#604](https://github.com/reearth/reearth-flow/pull/604)) [`eff2db`](https://github.com/reearth/reearth-flow/commit/eff2db)
- - fix action search ([#579](https://github.com/reearth/reearth-flow/pull/579)) [`87b536`](https://github.com/reearth/reearth-flow/commit/87b536)
- New logo + a little ui tweaks ([#562](https://github.com/reearth/reearth-flow/pull/562)) [`3b31e8`](https://github.com/reearth/reearth-flow/commit/3b31e8)
- - deps upgrade ([#526](https://github.com/reearth/reearth-flow/pull/526)) [`a27e0c`](https://github.com/reearth/reearth-flow/commit/a27e0c)
- Edge reconnect functionality ([#492](https://github.com/reearth/reearth-flow/pull/492)) [`97cdf9`](https://github.com/reearth/reearth-flow/commit/97cdf9)
- Improved shortcuts dialog ui ([#486](https://github.com/reearth/reearth-flow/pull/486)) [`bc007a`](https://github.com/reearth/reearth-flow/commit/bc007a)
- - deps upgrade ([#401](https://github.com/reearth/reearth-flow/pull/401)) [`113ed2`](https://github.com/reearth/reearth-flow/commit/113ed2)
- Allow all ports on localhost. Cleaner and simpler ([#370](https://github.com/reearth/reearth-flow/pull/370)) [`8c16d6`](https://github.com/reearth/reearth-flow/commit/8c16d6)
- Feat[worker]: add new modules and dependencies to worker crate ([#152](https://github.com/reearth/reearth-flow/pull/152)) [`07897d`](https://github.com/reearth/reearth-flow/commit/07897d)
- AttributeDuplicateFilter ([#123](https://github.com/reearth/reearth-flow/pull/123)) [`886bf4`](https://github.com/reearth/reearth-flow/commit/886bf4)
- AttributeStringSearcher ([#121](https://github.com/reearth/reearth-flow/pull/121)) [`133602`](https://github.com/reearth/reearth-flow/commit/133602)
- Feat add reearth-flow-state crate and dependencies ([#50](https://github.com/reearth/reearth-flow/pull/50)) [`edc731`](https://github.com/reearth/reearth-flow/commit/edc731)
- Bump thiserror from 1.0.56 to 1.0.57 ([#45](https://github.com/reearth/reearth-flow/pull/45)) [`775d98`](https://github.com/reearth/reearth-flow/commit/775d98)
- Bump chrono from 0.4.33 to 0.4.34 ([#46](https://github.com/reearth/reearth-flow/pull/46)) [`fb2975`](https://github.com/reearth/reearth-flow/commit/fb2975)