# Rust migration plan: sources (Java)

1 package, 5934 source files (336199 lines), 0 test files, 0 UI files, grouped into 456 units.

| Ready | Caution | Blocked | Keep in source language |
| ---: | ---: | ---: | ---: |
| 114 | 340 | 2 | 0 |

> 64 files had parse errors; their units are marked caution.

## Start here

Best first ports: safe to port (readiness) and worth porting (loops and string work, tests, size).

| # | Unit | Lines | Priority | Readiness | Tests | Bridge | Main risks |
| ---: | --- | ---: | ---: | ---: | ---: | --- | --- |
| 1 | `uk/co/screamingfrog/ui/` | 171 | 58 | 96 | 0 | JNI | - |
| 2 | `uk/co/screamingfrog/utils/k/` | 87 | 58 | 92 | 0 | JNI | Dynamic typing (1); Global and app state (1); Exceptions (5) |
| 3 | `uk/co/screamingfrog/utils/ab/` | 96 | 57 | 86 | 0 | JNI | Dynamic typing (1); Callback-shaped APIs (1); Exceptions (2) |
| 4 | `seo/spider/c/` | 255 | 55 | 90 | 0 | JNI | Global and app state (1) |
| 5 | `seo/spider/config/a/` | 169 | 54 | 88 | 0 | JNI | Class inheritance (2); Null references (2); Exceptions (4) |
| 6 | `uk/co/screamingfrog/seospider/network/httpclient/` | 99 | 50 | 80 | 0 | JNI | Hash iteration order (2); Dynamic typing (2); Callback-shaped APIs (1) |
| 7 | `uk/co/screamingfrog/utils/be/` | 98 | 50 | 79 | 0 | JNI | Concurrency (2); Dynamic typing (1); Class inheritance (1) |
| 8 | `uk/co/screamingfrog/utils/c/` | 36 | 49 | 89 | 0 | JNI | Dynamic typing (2); Class inheritance (2); Callback-shaped APIs (2) |
| 9 | `uk/co/screamingfrog/seospider/scheduler/history/events/` | 185 | 49 | 78 | 0 | JNI | Dynamic typing (10); Class inheritance (6) |
| 10 | `uk/co/screamingfrog/utils/t/` | 39 | 46 | 83 | 0 | JNI | String offsets and slicing (7); Null references (1); Exceptions (3) |

### `uk/co/screamingfrog/ui/`

171 lines in 1 file, wave 8, priority 58, readiness 96, bridge **JNI**.

- Imports `uk/co/screamingfrog/seospider/api/`, `uk/co/screamingfrog/seospider/api/ai/`, `uk/co/screamingfrog/seospider/api/ga4/headers/`, `uk/co/screamingfrog/ui/crawloverview/d/`, `uk/co/screamingfrog/utils/bg/`: port them first, or port them together.
- No tests found: write characterization tests against the original code first.

### `uk/co/screamingfrog/utils/k/`

87 lines in 2 files, wave 0, priority 58, readiness 92, bridge **JNI**.

- Leaf: imports no other unit.
- No tests found: write characterization tests against the original code first.
- Dynamic typing x1: `uk/co/screamingfrog/utils/k/id1595569444.java:33`
- Global and app state x1: `uk/co/screamingfrog/utils/k/id1595569444.java:80`
- Exceptions x5: `uk/co/screamingfrog/utils/k/id1595569444.java:31`, `uk/co/screamingfrog/utils/k/id1595569444.java:54`, `uk/co/screamingfrog/utils/k/id1595569444.java:58`

### `uk/co/screamingfrog/utils/ab/`

96 lines in 2 files, wave 2, priority 57, readiness 86, bridge **JNI**.

- Imports `uk/co/screamingfrog/utils/ag/`: port it first, or port them together.
- No tests found: write characterization tests against the original code first.
- Dynamic typing x1: `uk/co/screamingfrog/utils/ab/id1595569444.java:23`
- Callback-shaped APIs x1: `uk/co/screamingfrog/utils/ab/id1595569444.java:23`
- Exceptions x2: `uk/co/screamingfrog/utils/ab/id1595569444.java:74`, `uk/co/screamingfrog/utils/ab/id1595569444.java:76`

### `seo/spider/c/`

255 lines in 2 files, wave 9, priority 55, readiness 90, bridge **JNI**.

- Imports `uk/co/screamingfrog/utils/z/`: port it first, or port them together.
- No tests found: write characterization tests against the original code first.
- Global and app state x1: `seo/spider/c/id1595569444.java:5`

### `seo/spider/config/a/`

169 lines in 5 files, wave 7, priority 54, readiness 88, bridge **JNI**.

- Imports `seo/spider/config/`, `uk/co/screamingfrog/db/utils/`, `uk/co/screamingfrog/utils/utils/`: port them first, or port them together.
- No tests found: write characterization tests against the original code first.
- Class inheritance x2: `seo/spider/config/a/id.java:9`, `seo/spider/config/a/id1595569444.java:6`
- Null references x2: `seo/spider/config/a/id.java:55`, `seo/spider/config/a/id1302500759.java:18`
- Exceptions x4: `seo/spider/config/a/id.java:24`, `seo/spider/config/a/id.java:26`, `seo/spider/config/a/id1302500759.java:20`

## Order by package

Packages come after the workspace packages they use. Inside a package, port by wave: a unit's imports are in earlier waves.

### 1. sources (`.`, portable, 0 test files)

| Wave | Unit | Status | Lines | Readiness | Bridge | Main risks |
| ---: | --- | --- | ---: | ---: | --- | --- |
| 0 | `uk/co/screamingfrog/utils/ao/` | ready | 16 | 100 | JNI | - |
| 0 | `uk/co/screamingfrog/utils/q/` | ready | 6 | 100 | JNI | - |
| 0 | `uk/co/screamingfrog/utils/au/` | ready | 8 | 99 | JNI | Clock and random numbers (1) |
| 0 | `uk/co/screamingfrog/seospider/ab/` | ready | 12 | 98 | JNI | Class inheritance (1) |
| 0 | `uk/co/screamingfrog/utils/co2/` | caution | 50 | 97 | JNI | - |
| 0 | `uk/co/screamingfrog/utils/y/` | caution | 20 | 96 | JNI | Null references (2) |
| 0 | `seo/spider/d/` | caution | 50 | 95 | JNI | Callback-shaped APIs (2) |
| 0 | `uk/co/screamingfrog/utils/aa/` | ready | 30 | 94 | JNI | Callback-shaped APIs (2); Dynamic typing (1) |
| 0 | `uk/co/screamingfrog/utils/af/` | caution | 38 | 94 | JNI | Class inheritance (1); Callback-shaped APIs (1) |
| 0 | `uk/co/screamingfrog/utils/al/a/` | caution | 37 | 94 | JNI | Callback-shaped APIs (2); Dynamic typing (1) |
| 0 | `uk/co/screamingfrog/utils/ar/` | caution | 89 | 94 | JNI | Class inheritance (1); Callback-shaped APIs (1) |
| 0 | `uk/co/screamingfrog/utils/s/` | caution | 20 | 94 | JNI | - |
| 0 | `seo/spider/g/` | ready | 15 | 93 | JNI | Regex features the `regex` crate lacks (1); Class inheritance (1) |
| 0 | `uk/co/screamingfrog/utils/bg/f/c/` | ready | 88 | 92 | JNI | Global and app state (1) |
| 0 | `uk/co/screamingfrog/utils/k/` | ready | 87 | 92 | JNI | Dynamic typing (1); Global and app state (1) |
| 0 | `uk/co/screamingfrog/utils/o/` | ready | 33 | 91 | JNI | - |
| 0 | `uk/co/screamingfrog/seospider/aa/` | caution | 23 | 89 | JNI | - |
| 0 | `uk/co/screamingfrog/utils/c/` | ready | 36 | 89 | JNI | Dynamic typing (2); Class inheritance (2) |
| 0 | `uk/co/screamingfrog/utils/h/` | ready | 145 | 89 | JNI | Callback-shaped APIs (2); Dynamic typing (1) |
| 0 | `uk/co/screamingfrog/seospider/api/pagespeed/json/b/` | ready | 118 | 87 | JNI | Dynamic typing (3); Null references (3) |
| 0 | `uk/co/screamingfrog/seospider/structured/data/b/` | caution | 32 | 85 | JNI | Regex features the `regex` crate lacks (1); Regexes built at runtime (1) |
| 0 | `uk/co/screamingfrog/seospider/u/a/e/` | caution | 74 | 85 | JNI | Division and modulo (3); Dynamic typing (2) |
| 0 | `uk/co/screamingfrog/utils/ac/` | caution | 56 | 85 | JNI | Null references (3); Dynamic typing (1) |
| 0 | `uk/co/screamingfrog/utils/an/` | caution | 33 | 84 | JNI | Dynamic typing (5); Callback-shaped APIs (1) |
| 0 | `uk/co/screamingfrog/utils/be/a/` | ready | 64 | 84 | JNI | String offsets and slicing (1); Null references (6) |
| 0 | `uk/co/screamingfrog/utils/t/` | ready | 39 | 83 | JNI | String offsets and slicing (7); Null references (1) |
| 0 | `uk/co/screamingfrog/utils/u/` | caution | 68 | 83 | JNI | Callback-shaped APIs (2); Class inheritance (1) |
| 0 | `uk/co/screamingfrog/utils/av/` | caution | 105 | 82 | JNI | Null references (4); Callback-shaped APIs (2) |
| 0 | `uk/co/screamingfrog/utils/bf/` | caution | 120 | 82 | JNI | Concurrency (9); Class inheritance (3) |
| 0 | `uk/co/screamingfrog/seospider/api/ga4/dimensions/` | ready | 127 | 80 | JNI | Class inheritance (6); Dynamic typing (2) |
| 0 | `uk/co/screamingfrog/seospider/network/httpclient/` | ready | 99 | 80 | JNI | Hash iteration order (2); Dynamic typing (2) |
| 0 | `uk/co/screamingfrog/utils/aq/` | caution | 66 | 79 | JNI | Dynamic typing (3); Reflection and prototypes (3) |
| 0 | `uk/co/screamingfrog/seospider/r/` | caution | 55 | 78 | JNI | String offsets and slicing (2); Dynamic typing (3) |
| 0 | `uk/co/screamingfrog/seospider/scheduler/history/events/` | ready | 185 | 78 | JNI | Dynamic typing (10); Class inheritance (6) |
| 0 | `uk/co/screamingfrog/seospider/api/pagespeed/b/` | caution | 173 | 77 | JNI | Null references (8); Dynamic typing (6) |
| 0 | `uk/co/screamingfrog/seospider/api/ga4/d/` | ready | 135 | 76 | JNI | Null references (5); Dynamic typing (3) |
| 0 | `uk/co/screamingfrog/seospider/api/pagespeed/json/a/b/` | ready | 115 | 75 | JNI | Dynamic typing (11); Reflection and prototypes (9) |
| 0 | `uk/co/screamingfrog/utils/f/` | caution | 259 | 73 | JNI | String offsets and slicing (2); Class inheritance (3) |
| 0 | `uk/co/screamingfrog/util/b/` | ready | 216 | 72 | JNI | Null references (12); Concurrency (4) |
| 0 | `uk/co/screamingfrog/seospider/api/pagespeed/b/a/` | ready | 375 | 68 | JNI | Class inheritance (22); Null references (7) |
| 0 | `uk/co/screamingfrog/seospider/y/` | caution | 147 | 68 | JNI | String offsets and slicing (7); Regex features the `regex` crate lacks (2) |
| 0 | `uk/co/screamingfrog/util/iso/` | ready | 780 | 68 | JNI | Callback-shaped APIs (9) |
| 0 | `uk/co/screamingfrog/utils/ba/` | caution | 348 | 68 | JNI | String offsets and slicing (1); Dynamic typing (7) |
| 0 | `uk/co/screamingfrog/utils/bg/h/` | caution | 298 | 67 | JNI | Null references (3); Callback-shaped APIs (2) |
| 0 | `uk/co/screamingfrog/utils/ax/` | caution | 268 | 65 | JNI | Hash iteration order (1); Callback-shaped APIs (13) |
| 0 | `uk/co/screamingfrog/seospider/api/majestic/a/` | caution | 563 | 63 | JNI | Dynamic typing (10); Null references (8) |
| 0 | `uk/co/screamingfrog/seospider/api/c/b/b/` | ready | 203 | 60 | JNI | Dynamic typing (14); Reflection and prototypes (12) |
| 0 | `uk/co/screamingfrog/seospider/api/c/b/c/` | caution | 494 | 60 | JNI | Dynamic typing (20); Reflection and prototypes (18) |
| 0 | `uk/co/screamingfrog/utils/bg/f/b/` | caution | 214 | 58 | JNI | Callback-shaped APIs (6); Dynamic typing (3) |
| 0 | `uk/co/screamingfrog/utils/al/` | caution | 360 | 49 | JNI | String offsets and slicing (3); Dynamic typing (10) |
| 0 | `uk/co/screamingfrog/seospider/structured/data/b/a/` | caution | 377 | 41 | JNI | Null references (20); Dynamic typing (19) |
| 0 | `uk/co/screamingfrog/seospider/structured/data/b/c/` | caution | 245 | 39 | JNI | String offsets and slicing (14); Dynamic typing (15) |
| 0 | `uk/co/screamingfrog/utils/ah/` | caution | 439 | 38 | JNI | Regex features the `regex` crate lacks (8); Regexes built at runtime (2) |
| 0 | `uk/co/screamingfrog/utils/be/a/a/` | caution | 390 | 34 | JNI | Regex features the `regex` crate lacks (16); Hash iteration order (2) |
| 0 | `uk/co/screamingfrog/seospider/aq/a/a/` | caution | 416 | 28 | JNI | Regexes built at runtime (2); String offsets and slicing (1) |
| 0 | `uk/co/screamingfrog/utils/az/` | caution | 665 | 23 | JNI | Null references (30); Dynamic typing (22) |
| 0 | `uk/co/screamingfrog/utils/w/` | caution | 497 | 22 | JNI | String offsets and slicing (5); Hash iteration order (4) |
| 0 | `uk/co/screamingfrog/utils/bg/o/` | caution | 323 | 14 | JNI | String offsets and slicing (3); Regex features the `regex` crate lacks (2) |
| 0 | `uk/co/screamingfrog/utils/updatechecker/` | caution | 468 | 11 | JNI | String offsets and slicing (3); Regex features the `regex` crate lacks (2) |
| 0 | `uk/co/screamingfrog/seospider/x/b/` | caution | 1080 | 1 | JNI | String offsets and slicing (16); Regex features the `regex` crate lacks (5) |
| 0 | `uk/co/screamingfrog/seospider/api/pagespeed/json/a/a/a/` | caution | 2970 | 0 | JNI | Hash iteration order (1); Dynamic typing (259) |
| 0 | `uk/co/screamingfrog/seospider/structured/data/b/b/` | caution | 1121 | 0 | JNI | String offsets and slicing (16); Hash iteration order (9) |
| 0 | `uk/co/screamingfrog/utils/b/` | caution | 2440 | 0 | JNI | Dynamic typing (134); Null references (44) |
| 0 | `uk/co/screamingfrog/utils/bh/` | caution | 1125 | 0 | JNI | String offsets and slicing (17); Regexes built at runtime (3) |
| 0 | `uk/co/screamingfrog/utils/l/` | caution | 934 | 0 | JNI | Hash iteration order (7); String offsets and slicing (1) |
| 0 | `uk/co/screamingfrog/utils/utils/` | caution | 2773 | 0 | JNI | String offsets and slicing (16); Hash iteration order (7) |
| 1 | `uk/co/screamingfrog/seospider/ae/` | caution | 30 | 98 | JNI | Exceptions (2) |
| 1 | `uk/co/screamingfrog/seospider/u/b/a/` | ready | 26 | 97 | JNI | Callback-shaped APIs (1) |
| 1 | `uk/co/screamingfrog/seospider/structured/data/e/` | ready | 77 | 91 | JNI | Dynamic typing (1); Class inheritance (1) |
| 1 | `uk/co/screamingfrog/seospider/api/c/b/a/` | ready | 49 | 87 | JNI | Null references (2); Dynamic typing (1) |
| 1 | `uk/co/screamingfrog/seospider/data/link/` | ready | 20 | 87 | JNI | Class inheritance (1) |
| 1 | `uk/co/screamingfrog/utils/bl/` | caution | 113 | 84 | JNI | Dynamic typing (2); Reflection and prototypes (2) |
| 1 | `uk/co/screamingfrog/util/a/a/` | caution | 86 | 83 | JNI | Dynamic typing (6); Reflection and prototypes (6) |
| 1 | `uk/co/screamingfrog/utils/bg/m/a/a/` | caution | 67 | 82 | JNI | Class inheritance (2); Callback-shaped APIs (2) |
| 1 | `seo/spider/util/a/` | ready | 122 | 80 | JNI | Null references (6); Callback-shaped APIs (3) |
| 1 | `uk/co/screamingfrog/utils/bg/i/` | ready | 34 | 79 | JNI | Dynamic typing (1); Class inheritance (1) |
| 1 | `uk/co/screamingfrog/utils/g/a/` | caution | 188 | 72 | JNI | Null references (10); Dynamic typing (6) |
| 1 | `uk/co/screamingfrog/utils/jna/` | caution | 84 | 72 | JNI | Hash iteration order (4); Callback-shaped APIs (2) |
| 1 | `uk/co/screamingfrog/utils/updatechecker/a/` | ready | 191 | 68 | JNI | Dynamic typing (5); Class inheritance (4) |
| 1 | `uk/co/screamingfrog/seospider/az/` | ready | 170 | 65 | JNI | String offsets and slicing (11); Regex features the `regex` crate lacks (2) |
| 1 | `uk/co/screamingfrog/seospider/u/a/d/` | ready | 255 | 65 | JNI | Integer width and overflow (14); Division and modulo (13) |
| 1 | `uk/co/screamingfrog/utils/ag/` | caution | 146 | 65 | JNI | Regex features the `regex` crate lacks (3); String offsets and slicing (1) |
| 1 | `uk/co/screamingfrog/seospider/u/a/c/` | caution | 456 | 60 | JNI | Integer width and overflow (50); Division and modulo (22) |
| 1 | `uk/co/screamingfrog/utils/bg/f/l/` | caution | 105 | 58 | JNI | Callback-shaped APIs (8); Null references (4) |
| 1 | `uk/co/screamingfrog/utils/am/` | caution | 209 | 56 | JNI | String offsets and slicing (4); Regex features the `regex` crate lacks (2) |
| 1 | `uk/co/screamingfrog/utils/bg/b/a/` | caution | 166 | 48 | JNI | Callback-shaped APIs (10); Dynamic typing (4) |
| 1 | `uk/co/screamingfrog/utils/a/a/` | caution | 375 | 46 | JNI | Callback-shaped APIs (40); Dynamic typing (25) |
| 1 | `uk/co/screamingfrog/utils/d/a/` | caution | 821 | 44 | JNI | Callback-shaped APIs (23); Class inheritance (13) |
| 1 | `uk/co/screamingfrog/utils/archive/` | caution | 470 | 43 | JNI | Dynamic typing (16); Null references (10) |
| 1 | `uk/co/screamingfrog/seospider/structured/data/e/c/` | caution | 561 | 32 | JNI | Dynamic typing (27); Reflection and prototypes (22) |
| 1 | `uk/co/screamingfrog/utils/aw/` | caution | 507 | 29 | JNI | Dynamic typing (20); Null references (15) |
| 1 | `uk/co/screamingfrog/utils/bi/` | caution | 372 | 26 | JNI | String offsets and slicing (16); Regex features the `regex` crate lacks (4) |
| 1 | `uk/co/screamingfrog/seospider/aq/a/` | caution | 551 | 23 | JNI | Hash iteration order (2); Regex features the `regex` crate lacks (1) |
| 1 | `uk/co/screamingfrog/utils/bg/` | caution | 402 | 22 | JNI | String offsets and slicing (2); Callback-shaped APIs (22) |
| 1 | `uk/co/screamingfrog/seospider/ah/` | caution | 297 | 20 | JNI | String offsets and slicing (5); Regexes built at runtime (3) |
| 1 | `uk/co/screamingfrog/utils/bc/` | caution | 437 | 14 | JNI | String offsets and slicing (27); Regex features the `regex` crate lacks (2) |
| 1 | `uk/co/screamingfrog/utils/bg/m/b/` | caution | 586 | 14 | JNI | Class inheritance (32); Callback-shaped APIs (24) |
| 1 | `uk/co/screamingfrog/utils/bg/f/h/` | caution | 593 | 12 | JNI | Callback-shaped APIs (27); Dynamic typing (6) |
| 1 | `uk/co/screamingfrog/db/utils/b/` | caution | 1475 | 0 | JNI | Hash iteration order (3); Null references (99) |
| 1 | `uk/co/screamingfrog/seospider/api/pagespeed/json/a/a/` | caution | 2446 | 0 | JNI | Dynamic typing (200); Reflection and prototypes (129) |
| 1 | `uk/co/screamingfrog/utils/bg/j/b/` | caution | 673 | 0 | JNI | String offsets and slicing (5); Dynamic typing (23) |
| 2 | `uk/co/screamingfrog/seospider/api/c/b/` | ready | 110 | 95 | JNI | Class inheritance (1) |
| 2 | `uk/co/screamingfrog/utils/colours/` | ready | 56 | 89 | JNI | Dynamic typing (2); Class inheritance (1) |
| 2 | `uk/co/screamingfrog/utils/bg/f/b/a/` | caution | 57 | 88 | JNI | Dynamic typing (1) |
| 2 | `uk/co/screamingfrog/seospider/api/pagespeed/json/deserializers/` | ready | 28 | 86 | JNI | Dynamic typing (4); Null references (2) |
| 2 | `uk/co/screamingfrog/utils/ab/` | ready | 96 | 86 | JNI | Dynamic typing (1); Callback-shaped APIs (1) |
| 2 | `uk/co/screamingfrog/seospider/api/ga4/f/` | ready | 40 | 85 | JNI | Hash iteration order (1); Reflection and prototypes (2) |
| 2 | `uk/co/screamingfrog/seospider/api/ahrefs/models/` | ready | 327 | 84 | JNI | Exceptions (4) |
| 2 | `uk/co/screamingfrog/utils/r/` | caution | 77 | 84 | JNI | Callback-shaped APIs (8); Null references (2) |
| 2 | `uk/co/screamingfrog/seospider/data/b/` | caution | 135 | 83 | JNI | Reflection and prototypes (4); Dynamic typing (3) |
| 2 | `uk/co/screamingfrog/seospider/api/ga4/dimension_filter/` | ready | 105 | 79 | JNI | Dynamic typing (3); Reflection and prototypes (2) |
| 2 | `uk/co/screamingfrog/seospider/aq/` | caution | 147 | 79 | JNI | Null references (5); Class inheritance (3) |
| 2 | `seo/spider/time/` | caution | 79 | 70 | JNI | Division and modulo (7); Class inheritance (2) |
| 2 | `uk/co/screamingfrog/seospider/linkpath/` | caution | 266 | 47 | JNI | String offsets and slicing (1); Regex features the `regex` crate lacks (1) |
| 2 | `uk/co/screamingfrog/utils/bg/n/` | caution | 257 | 46 | JNI | Callback-shaped APIs (10); Null references (8) |
| 2 | `uk/co/screamingfrog/utils/bk/` | caution | 256 | 40 | JNI | String offsets and slicing (8); Null references (11) |
| 2 | `uk/co/screamingfrog/utils/bg/f/` | caution | 329 | 34 | JNI | Callback-shaped APIs (19); Null references (16) |
| 3 | `uk/co/screamingfrog/utils/m/a/` | ready | 31 | 99 | JNI | - |
| 3 | `uk/co/screamingfrog/utils/api/google/` | ready | 55 | 92 | JNI | Class inheritance (1) |
| 3 | `uk/co/screamingfrog/utils/bg/f/j/` | caution | 22 | 87 | JNI | Dynamic typing (1); Callback-shaped APIs (1) |
| 3 | `uk/co/screamingfrog/utils/bg/f/a/` | ready | 76 | 73 | JNI | Callback-shaped APIs (1); Null references (1) |
| 3 | `uk/co/screamingfrog/seospider/api/ahrefs/models/limitsandusage/` | caution | 242 | 69 | JNI | Dynamic typing (8); Reflection and prototypes (8) |
| 3 | `uk/co/screamingfrog/utils/bg/f/g/` | caution | 103 | 67 | JNI | Null references (4); Callback-shaped APIs (3) |
| 3 | `uk/co/screamingfrog/utils/ace_editor/` | caution | 369 | 42 | JNI | Callback-shaped APIs (13); Null references (12) |
| 3 | `uk/co/screamingfrog/utils/ad/` | caution | 651 | 9 | JNI | String offsets and slicing (10); Regex features the `regex` crate lacks (1) |
| 3 | `uk/co/screamingfrog/db/utils/` | caution | 1166 | 0 | JNI | String offsets and slicing (6); Hash iteration order (4) |
| 3 | `uk/co/screamingfrog/utils/v/a/` | caution | 1397 | 0 | JNI | Regex features the `regex` crate lacks (5); String offsets and slicing (4) |
| 4 | `uk/co/screamingfrog/utils/as/` | caution | 20 | 96 | JNI | Global and app state (1); Exceptions (2) |
| 4 | `uk/co/screamingfrog/seospider/api/ga4/a/` | caution | 97 | 80 | JNI | Class inheritance (3); Callback-shaped APIs (3) |
| 4 | `uk/co/screamingfrog/db/utils/a/` | ready | 143 | 76 | JNI | Concurrency (6); Callback-shaped APIs (4) |
| 4 | `uk/co/screamingfrog/utils/bg/j/` | caution | 61 | 70 | JNI | Dynamic typing (3); Null references (3) |
| 4 | `uk/co/screamingfrog/utils/bg/m/a/b/` | caution | 212 | 68 | JNI | String offsets and slicing (1); Null references (6) |
| 4 | `uk/co/screamingfrog/utils/at/` | caution | 282 | 67 | JNI | Callback-shaped APIs (21); Dynamic typing (4) |
| 4 | `uk/co/screamingfrog/utils/e/` | caution | 219 | 50 | JNI | Regex features the `regex` crate lacks (3); Null references (10) |
| 4 | `uk/co/screamingfrog/utils/ae/` | caution | 424 | 35 | JNI | Dynamic typing (7); Concurrency (5) |
| 4 | `uk/co/screamingfrog/utils/x/` | caution | 618 | 27 | JNI | String offsets and slicing (2); Dynamic typing (19) |
| 4 | `uk/co/screamingfrog/utils/aj/` | caution | 644 | 23 | JNI | String offsets and slicing (2); Null references (12) |
| 4 | `uk/co/screamingfrog/seospider/structured/data/e/a/` | caution | 1978 | 0 | JNI | String offsets and slicing (5); Regex features the `regex` crate lacks (5) |
| 5 | `uk/co/screamingfrog/utils/aj/a/a/` | caution | 198 | 72 | JNI | Class inheritance (6); Global and app state (5) |
| 5 | `uk/co/screamingfrog/utils/a/` | caution | 459 | 38 | JNI | Hash iteration order (2); Callback-shaped APIs (10) |
| 5 | `uk/co/screamingfrog/utils/bootstrap/` | caution | 510 | 31 | JNI | Regex features the `regex` crate lacks (2); Regexes built at runtime (1) |
| 5 | `uk/co/screamingfrog/seospider/structured/data/e/b/` | caution | 814 | 9 | JNI | Hash iteration order (6); Regex features the `regex` crate lacks (3) |
| 5 | `uk/co/screamingfrog/utils/i/` | caution | 886 | 7 | JNI | Hash iteration order (4); Regexes built at runtime (1) |
| 6 | `seo/spider/google/b/` | ready | 38 | 93 | JNI | Class inheritance (1); Clock and random numbers (1) |
| 6 | `uk/co/screamingfrog/utils/p/` | caution | 88 | 82 | JNI | Regex features the `regex` crate lacks (2); Global and app state (5) |
| 6 | `uk/co/screamingfrog/utils/aj/a/` | caution | 157 | 81 | JNI | Null references (3); Class inheritance (1) |
| 6 | `uk/co/screamingfrog/utils/ay/` | caution | 83 | 81 | JNI | String offsets and slicing (1); Callback-shaped APIs (2) |
| 6 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/presets_list/` | ready | 94 | 78 | JNI | Dynamic typing (2); Class inheritance (2) |
| 6 | `seo/spider/config/ai/anthropic/` | ready | 173 | 77 | JNI | Dynamic typing (6); Class inheritance (3) |
| 6 | `seo/spider/config/ai/gemini/` | ready | 176 | 77 | JNI | Dynamic typing (6); Class inheritance (3) |
| 6 | `seo/spider/config/ai/ollama/` | ready | 175 | 77 | JNI | Dynamic typing (6); Class inheritance (3) |
| 6 | `seo/spider/config/ai/openai/` | ready | 177 | 77 | JNI | Dynamic typing (6); Class inheritance (3) |
| 6 | `uk/co/screamingfrog/seospider/structured/data/raw/` | caution | 244 | 69 | JNI | Callback-shaped APIs (8); Dynamic typing (5) |
| 6 | `uk/co/screamingfrog/utils/j/` | caution | 179 | 69 | JNI | Callback-shaped APIs (9); Dynamic typing (3) |
| 6 | `seo/spider/configwindows/google/service/` | ready | 125 | 67 | JNI | Callback-shaped APIs (13); Dynamic typing (2) |
| 6 | `seo/spider/googleanalytics/metricitems/` | caution | 132 | 64 | JNI | Null references (8); Dynamic typing (5) |
| 6 | `uk/co/screamingfrog/utils/bj/` | caution | 213 | 64 | JNI | Callback-shaped APIs (12); Dynamic typing (10) |
| 6 | `uk/co/screamingfrog/seospider/url_path_limits/` | caution | 119 | 60 | JNI | Regex features the `regex` crate lacks (2); Regexes built at runtime (1) |
| 6 | `uk/co/screamingfrog/seospider/api/ga4/metric_items/` | caution | 159 | 59 | JNI | Null references (9); Class inheritance (7) |
| 6 | `seo/spider/config/google/` | caution | 263 | 53 | JNI | Callback-shaped APIs (18); Dynamic typing (14) |
| 6 | `uk/co/screamingfrog/seospider/api/e/` | ready | 175 | 52 | JNI | String offsets and slicing (4); Hash iteration order (2) |
| 6 | `uk/co/screamingfrog/seospider/structured/data/a/b/` | ready | 372 | 51 | JNI | Hash iteration order (2); Dynamic typing (23) |
| 6 | `uk/co/screamingfrog/seospider/ui/d/` | caution | 390 | 49 | JNI | Dynamic typing (20); Callback-shaped APIs (16) |
| 6 | `uk/co/screamingfrog/seospider/api/d/a/` | caution | 765 | 46 | JNI | Callback-shaped APIs (17); Class inheritance (8) |
| 6 | `uk/co/screamingfrog/seospider/ui/crawl_config/c/b/a/` | caution | 335 | 45 | JNI | Callback-shaped APIs (13); Dynamic typing (8) |
| 6 | `uk/co/screamingfrog/seospider/api/ahrefs/models/batchanalysis/` | caution | 852 | 41 | JNI | Dynamic typing (18); Reflection and prototypes (15) |
| 6 | `uk/co/screamingfrog/seospider/ba/` | caution | 394 | 41 | JNI | String offsets and slicing (3); Regexes built at runtime (1) |
| 6 | `seo/spider/config/custom/javascript/` | caution | 389 | 40 | JNI | Dynamic typing (11); Global and app state (8) |
| 6 | `uk/co/screamingfrog/seospider/ar/` | caution | 528 | 39 | JNI | Callback-shaped APIs (35); Dynamic typing (26) |
| 6 | `seo/spider/config/json/schema_validators/` | caution | 632 | 35 | JNI | Hash iteration order (2); Null references (29) |
| 6 | `uk/co/screamingfrog/seospider/api/ga4/headers/` | caution | 586 | 32 | JNI | Null references (12); Dynamic typing (11) |
| 6 | `uk/co/screamingfrog/seospider/api/pagespeed/` | caution | 645 | 32 | JNI | Callback-shaped APIs (19); Dynamic typing (15) |
| 6 | `uk/co/screamingfrog/ui/visualisations/a/` | caution | 1230 | 30 | JNI | Class inheritance (15); Global and app state (13) |
| 6 | `uk/co/screamingfrog/seospider/storage/` | caution | 488 | 28 | JNI | Hash iteration order (2); Regexes built at runtime (1) |
| 6 | `seo/spider/googleanalytics/` | caution | 784 | 26 | JNI | Dynamic typing (15); Class inheritance (13) |
| 6 | `uk/co/screamingfrog/seospider/ui/b/` | caution | 591 | 21 | JNI | Callback-shaped APIs (25); Null references (24) |
| 6 | `uk/co/screamingfrog/seospider/q/a/` | caution | 2025 | 16 | JNI | Callback-shaped APIs (89); Class inheritance (76) |
| 6 | `uk/co/screamingfrog/seospider/ae/a/` | caution | 1085 | 14 | JNI | String offsets and slicing (3); Null references (36) |
| 6 | `seo/spider/google/searchconsole/` | caution | 920 | 10 | JNI | Callback-shaped APIs (28); Dynamic typing (23) |
| 6 | `uk/co/screamingfrog/seospider/api/inspection/json/` | caution | 819 | 10 | JNI | Hash iteration order (4); Dynamic typing (45) |
| 6 | `uk/co/screamingfrog/seospider/api/d/` | caution | 932 | 8 | JNI | Hash iteration order (4); Callback-shaped APIs (55) |
| 6 | `seo/spider/io/` | caution | 729 | 5 | JNI | Hash iteration order (2); String offsets and slicing (1) |
| 6 | `uk/co/screamingfrog/ui/crawloverview/b/` | caution | 712 | 4 | JNI | Hash iteration order (4); Dynamic typing (37) |
| 6 | `seo/spider/config/json/` | caution | 927 | 1 | JNI | String offsets and slicing (4); Hash iteration order (4) |
| 6 | `uk/co/screamingfrog/seospider/ui/crawl_config/c/b/d/` | caution | 766 | 1 | JNI | Callback-shaped APIs (48); Dynamic typing (23) |
| 6 | `seo/spider/columndata/` | caution | 3396 | 0 | JNI | String offsets and slicing (3); Null references (53) |
| 6 | `seo/spider/config/` | caution | 11618 | 0 | JNI | Hash iteration order (26); Regex features the `regex` crate lacks (17) |
| 6 | `seo/spider/config/ai/` | caution | 1721 | 0 | JNI | String offsets and slicing (3); Regex features the `regex` crate lacks (1) |
| 6 | `seo/spider/config/custom/search/` | caution | 528 | 0 | JNI | Regex features the `regex` crate lacks (4); Regexes built at runtime (3) |
| 6 | `seo/spider/e/` | caution | 7645 | 0 | JNI | Hash iteration order (45); String offsets and slicing (3) |
| 6 | `seo/spider/extraction/` | caution | 692 | 0 | JNI | Regex features the `regex` crate lacks (3); Regexes built at runtime (2) |
| 6 | `seo/spider/net/` | caution | 798 | 0 | JNI | String offsets and slicing (9); Hash iteration order (3) |
| 6 | `seo/spider/results/` | caution | 2648 | 0 | JNI | Hash iteration order (9); String offsets and slicing (2) |
| 6 | `seo/spider/seoelements/` | caution | 3176 | 0 | JNI | Hash iteration order (15); String offsets and slicing (4) |
| 6 | `seo/spider/sitemap/` | caution | 885 | 0 | JNI | Hash iteration order (7); String offsets and slicing (5) |
| 6 | `seo/spider/spider/` | caution | 7631 | 0 | JNI | Hash iteration order (15); Regexes built at runtime (6) |
| 6 | `seo/spider/ui/` | caution | 10911 | 0 | JNI | Hash iteration order (8); String offsets and slicing (3) |
| 6 | `seo/spider/ui/menu/` | caution | 3856 | 0 | JNI | Callback-shaped APIs (240); Dynamic typing (65) |
| 6 | `seo/spider/util/` | caution | 1420 | 0 | JNI | String offsets and slicing (14); Regex features the `regex` crate lacks (12) |
| 6 | `uk/co/screamingfrog/seospider/api/` | caution | 2719 | 0 | JNI | Hash iteration order (4); String offsets and slicing (3) |
| 6 | `uk/co/screamingfrog/seospider/api/ahrefs/` | caution | 986 | 0 | JNI | Hash iteration order (4); Dynamic typing (44) |
| 6 | `uk/co/screamingfrog/seospider/api/ai/` | caution | 1186 | 0 | JNI | Hash iteration order (5); String offsets and slicing (1) |
| 6 | `uk/co/screamingfrog/seospider/api/ga4/` | caution | 886 | 0 | JNI | String offsets and slicing (9); Hash iteration order (2) |
| 6 | `uk/co/screamingfrog/seospider/api/majestic/` | caution | 1023 | 0 | JNI | Hash iteration order (4); Callback-shaped APIs (48) |
| 6 | `uk/co/screamingfrog/seospider/as/a/` | caution | 7177 | 0 | JNI | Hash iteration order (12); String offsets and slicing (6) |
| 6 | `uk/co/screamingfrog/seospider/data/` | caution | 8109 | 0 | JNI | Hash iteration order (14); String offsets and slicing (10) |
| 6 | `uk/co/screamingfrog/seospider/n/b/` | caution | 8451 | 0 | JNI | String offsets and slicing (5); Hash iteration order (2) |
| 6 | `uk/co/screamingfrog/seospider/o/` | caution | 8228 | 0 | JNI | Hash iteration order (17); String offsets and slicing (7) |
| 6 | `uk/co/screamingfrog/seospider/scheduler/` | caution | 2844 | 0 | JNI | Hash iteration order (13); String offsets and slicing (1) |
| 6 | `uk/co/screamingfrog/seospider/storage/db/` | caution | 1519 | 0 | JNI | Hash iteration order (11); String offsets and slicing (2) |
| 6 | `uk/co/screamingfrog/seospider/structured/data/d/` | caution | 950 | 0 | JNI | Hash iteration order (5); Regexes built at runtime (3) |
| 6 | `uk/co/screamingfrog/ui/crawloverview/embeddings/` | caution | 1134 | 0 | JNI | Callback-shaped APIs (69); Dynamic typing (43) |
| 6 | `uk/co/screamingfrog/ui/visualisations/` | caution | 5076 | 0 | JNI | Hash iteration order (9); String offsets and slicing (8) |
| 6 | `uk/co/screamingfrog/utils/bg/b/` | caution | 5004 | 0 | JNI | Hash iteration order (13); String offsets and slicing (11) |
| 6 | `uk/co/screamingfrog/utils/bg/m/` | caution | 1149 | 0 | JNI | String offsets and slicing (3); Hash iteration order (2) |
| 6 | `uk/co/screamingfrog/utils/g/b/` | caution | 1394 | 0 | JNI | Hash iteration order (2); Regexes built at runtime (1) |
| 6 | `uk/co/screamingfrog/utils/presets_list/` | caution | 1074 | 0 | JNI | Callback-shaped APIs (71); Null references (36) |
| 7 | `uk/co/screamingfrog/seospider/api/pagespeed/json/a/` | ready | 26 | 99 | JNI | - |
| 7 | `seo/spider/b/` | ready | 20 | 97 | JNI | Class inheritance (1) |
| 7 | `uk/co/screamingfrog/seospider/api/ahrefs/a/` | ready | 129 | 97 | JNI | - |
| 7 | `uk/co/screamingfrog/seospider/i/` | ready | 34 | 97 | JNI | Class inheritance (1) |
| 7 | `seo/spider/ui/e/` | caution | 34 | 95 | JNI | - |
| 7 | `uk/co/screamingfrog/seospider/api/a/` | ready | 39 | 95 | JNI | Class inheritance (1); Concurrency (1) |
| 7 | `seo/spider/googleanalytics/a/` | caution | 159 | 93 | JNI | Global and app state (1); Exceptions (1) |
| 7 | `uk/co/screamingfrog/seospider/x/` | ready | 13 | 92 | JNI | Regex features the `regex` crate lacks (1); Dynamic typing (2) |
| 7 | `seo/spider/i/` | ready | 65 | 91 | JNI | Class inheritance (1); Callback-shaped APIs (1) |
| 7 | `uk/co/screamingfrog/utils/g/b/a/a/` | ready | 60 | 90 | JNI | Callback-shaped APIs (2); Null references (2) |
| 7 | `uk/co/screamingfrog/seospider/api/c/a/` | caution | 79 | 89 | JNI | Callback-shaped APIs (5); Null references (1) |
| 7 | `uk/co/screamingfrog/seospider/api/ga4/c/` | caution | 68 | 89 | JNI | Callback-shaped APIs (4); Dynamic typing (1) |
| 7 | `seo/spider/config/a/` | ready | 169 | 88 | JNI | Class inheritance (2); Null references (2) |
| 7 | `uk/co/screamingfrog/utils/bg/l/` | ready | 69 | 86 | JNI | Dynamic typing (5); Class inheritance (2) |
| 7 | `uk/co/screamingfrog/seospider/data/c/` | caution | 95 | 84 | JNI | Reflection and prototypes (4); Dynamic typing (3) |
| 7 | `uk/co/screamingfrog/utils/n/` | ready | 74 | 82 | JNI | Concurrency (4); Null references (3) |
| 7 | `uk/co/screamingfrog/seospider/ui/crawl_config/q/a/` | caution | 157 | 81 | JNI | Class inheritance (7) |
| 7 | `seo/spider/ui/k/` | caution | 60 | 80 | JNI | Dynamic typing (2); Null references (2) |
| 7 | `uk/co/screamingfrog/seospider/s/` | ready | 142 | 80 | JNI | Class inheritance (4); Callback-shaped APIs (3) |
| 7 | `uk/co/screamingfrog/seospider/ui/n/` | ready | 181 | 80 | JNI | Callback-shaped APIs (6); Dynamic typing (1) |
| 7 | `uk/co/screamingfrog/seospider/ui/i/` | caution | 80 | 79 | JNI | Callback-shaped APIs (2); Dynamic typing (1) |
| 7 | `uk/co/screamingfrog/seospider/ak/` | ready | 279 | 78 | JNI | Callback-shaped APIs (4); Concurrency (2) |
| 7 | `uk/co/screamingfrog/seospider/api/ga4/b/b/` | ready | 203 | 78 | JNI | Dynamic typing (5); Reflection and prototypes (3) |
| 7 | `uk/co/screamingfrog/seospider/ui/f/` | ready | 193 | 77 | JNI | Class inheritance (13); Callback-shaped APIs (2) |
| 7 | `uk/co/screamingfrog/utils/ai/` | ready | 128 | 77 | JNI | Callback-shaped APIs (6); Null references (4) |
| 7 | `uk/co/screamingfrog/utils/bg/f/i/` | caution | 107 | 77 | JNI | Callback-shaped APIs (3); Global and app state (3) |
| 7 | `uk/co/screamingfrog/seospider/api/inspection/a/` | ready | 112 | 75 | JNI | String offsets and slicing (2); Class inheritance (5) |
| 7 | `uk/co/screamingfrog/ui/visualisations/b/` | ready | 290 | 75 | JNI | Callback-shaped APIs (11); Class inheritance (7) |
| 7 | `uk/co/screamingfrog/seospider/structured/data/c/` | caution | 157 | 74 | JNI | Callback-shaped APIs (15); Null references (3) |
| 7 | `uk/co/screamingfrog/seospider/ui/e/` | ready | 102 | 74 | JNI | Null references (5); Callback-shaped APIs (4) |
| 7 | `uk/co/screamingfrog/seospider/o/a/` | ready | 87 | 73 | JNI | Hash iteration order (3); Callback-shaped APIs (4) |
| 7 | `uk/co/screamingfrog/seospider/ai/` | caution | 190 | 71 | JNI | Class inheritance (2); Null references (2) |
| 7 | `uk/co/screamingfrog/seospider/api/pagespeed/json/` | caution | 166 | 71 | JNI | Null references (16); Dynamic typing (8) |
| 7 | `uk/co/screamingfrog/utils/bg/a/` | ready | 101 | 71 | JNI | Callback-shaped APIs (6); Dynamic typing (1) |
| 7 | `seo/spider/google/searchconsole/a/` | ready | 217 | 69 | JNI | Callback-shaped APIs (3); Dynamic typing (2) |
| 7 | `seo/spider/spider/b/a/c/` | ready | 160 | 67 | JNI | Regex features the `regex` crate lacks (2); Concurrency (8) |
| 7 | `uk/co/screamingfrog/utils/ak/` | ready | 171 | 66 | JNI | Hash iteration order (4); String offsets and slicing (1) |
| 7 | `uk/co/screamingfrog/seospider/scheduler/c/a/c/` | caution | 135 | 64 | JNI | Dynamic typing (6); Callback-shaped APIs (5) |
| 7 | `uk/co/screamingfrog/seospider/structured/data/a/` | ready | 278 | 64 | JNI | Callback-shaped APIs (20); Class inheritance (4) |
| 7 | `uk/co/screamingfrog/seospider/ui/crawl_config/h/` | ready | 78 | 64 | JNI | Callback-shaped APIs (8); Dynamic typing (2) |
| 7 | `uk/co/screamingfrog/seospider/k/` | caution | 684 | 63 | JNI | Class inheritance (15); Dynamic typing (3) |
| 7 | `seo/spider/ui/c/` | caution | 160 | 62 | JNI | Callback-shaped APIs (14); Dynamic typing (3) |
| 7 | `uk/co/screamingfrog/utils/g/` | ready | 242 | 61 | JNI | Dynamic typing (8); Callback-shaped APIs (3) |
| 7 | `uk/co/screamingfrog/seospider/data/a/` | ready | 196 | 60 | JNI | Hash iteration order (2); Callback-shaped APIs (10) |
| 7 | `uk/co/screamingfrog/seospider/ac/` | caution | 265 | 59 | JNI | Null references (15); Dynamic typing (8) |
| 7 | `uk/co/screamingfrog/utils/bg/c/` | caution | 157 | 59 | JNI | Regex features the `regex` crate lacks (1); Callback-shaped APIs (11) |
| 7 | `uk/co/screamingfrog/seospider/ui/c/` | ready | 220 | 58 | JNI | Callback-shaped APIs (23); Null references (4) |
| 7 | `uk/co/screamingfrog/seospider/api/pagespeed/a/` | caution | 175 | 57 | JNI | String offsets and slicing (2); Dynamic typing (7) |
| 7 | `uk/co/screamingfrog/seospider/htmldiff/` | ready | 174 | 57 | JNI | Null references (8); Callback-shaped APIs (7) |
| 7 | `uk/co/screamingfrog/seospider/ui/j/` | ready | 279 | 55 | JNI | Callback-shaped APIs (15); Class inheritance (4) |
| 7 | `uk/co/screamingfrog/seospider/an/` | caution | 504 | 54 | JNI | Callback-shaped APIs (19); Concurrency (12) |
| 7 | `uk/co/screamingfrog/seospider/u/a/b/` | ready | 234 | 54 | JNI | String offsets and slicing (1); Callback-shaped APIs (13) |
| 7 | `uk/co/screamingfrog/seospider/v/` | ready | 170 | 54 | JNI | Hash iteration order (3); Regex features the `regex` crate lacks (2) |
| 7 | `uk/co/screamingfrog/seospider/ui/crawl_config/j/` | ready | 307 | 53 | JNI | Regex features the `regex` crate lacks (1); Regexes built at runtime (1) |
| 7 | `uk/co/screamingfrog/util/` | ready | 337 | 51 | JNI | Concurrency (17); Callback-shaped APIs (16) |
| 7 | `uk/co/screamingfrog/utils/bg/f/e/` | ready | 175 | 51 | JNI | Callback-shaped APIs (13); Dynamic typing (6) |
| 7 | `uk/co/screamingfrog/seospider/al/` | caution | 434 | 48 | JNI | Dynamic typing (17); Null references (16) |
| 7 | `uk/co/screamingfrog/seospider/ui/k/` | caution | 159 | 48 | JNI | Callback-shaped APIs (8); Null references (7) |
| 7 | `uk/co/screamingfrog/utils/bg/k/` | caution | 275 | 48 | JNI | Callback-shaped APIs (27); Null references (6) |
| 7 | `seo/spider/google/searchconsole/b/` | caution | 662 | 46 | JNI | Callback-shaped APIs (17); Dynamic typing (11) |
| 7 | `uk/co/screamingfrog/seospider/au/a/` | caution | 714 | 46 | JNI | Callback-shaped APIs (16); Null references (15) |
| 7 | `uk/co/screamingfrog/seospider/u/b/` | caution | 564 | 45 | JNI | Regex features the `regex` crate lacks (3); Null references (23) |
| 7 | `uk/co/screamingfrog/seospider/ui/crawl_config/g/` | caution | 295 | 45 | JNI | Regex features the `regex` crate lacks (2); Regexes built at runtime (1) |
| 7 | `uk/co/screamingfrog/seospider/api/ga4/b/a/` | caution | 463 | 44 | JNI | Dynamic typing (33); Reflection and prototypes (18) |
| 7 | `seo/spider/a/` | caution | 277 | 42 | JNI | String offsets and slicing (4); Hash iteration order (3) |
| 7 | `uk/co/screamingfrog/seospider/scheduler/b/` | caution | 468 | 42 | JNI | Regexes built at runtime (2); Dynamic typing (5) |
| 7 | `seo/spider/spider/b/a/b/` | caution | 334 | 41 | JNI | Hash iteration order (7); Regexes built at runtime (1) |
| 7 | `uk/co/screamingfrog/utils/bb/` | caution | 452 | 40 | JNI | Class inheritance (11); Dynamic typing (9) |
| 7 | `uk/co/screamingfrog/seospider/api/c/` | caution | 523 | 37 | JNI | Hash iteration order (2); Callback-shaped APIs (24) |
| 7 | `uk/co/screamingfrog/seospider/scheduler/a/` | caution | 550 | 37 | JNI | String offsets and slicing (3); Regex features the `regex` crate lacks (2) |
| 7 | `uk/co/screamingfrog/seospider/ui/d/a/` | caution | 418 | 35 | JNI | Callback-shaped APIs (22); Dynamic typing (20) |
| 7 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/visual/b/` | caution | 596 | 34 | JNI | Hash iteration order (2); Callback-shaped APIs (10) |
| 7 | `uk/co/screamingfrog/seospider/ui/q/b/` | caution | 467 | 34 | JNI | Callback-shaped APIs (24); Dynamic typing (14) |
| 7 | `seo/spider/ui/i/` | caution | 468 | 33 | JNI | Dynamic typing (41); Callback-shaped APIs (21) |
| 7 | `seo/spider/ui/g/` | caution | 1334 | 32 | JNI | Callback-shaped APIs (59); Dynamic typing (23) |
| 7 | `uk/co/screamingfrog/seospider/api/ga4/e/` | caution | 770 | 30 | JNI | Callback-shaped APIs (20); Dynamic typing (9) |
| 7 | `uk/co/screamingfrog/utils/g/b/a/` | caution | 301 | 30 | JNI | Dynamic typing (31); Callback-shaped APIs (11) |
| 7 | `uk/co/screamingfrog/seospider/ao/` | caution | 574 | 28 | JNI | Hash iteration order (2); Concurrency (34) |
| 7 | `uk/co/screamingfrog/seospider/c/` | caution | 783 | 28 | JNI | Hash iteration order (4); Regex features the `regex` crate lacks (3) |
| 7 | `uk/co/screamingfrog/seospider/scheduler/c/a/` | caution | 358 | 28 | JNI | Dynamic typing (15); Callback-shaped APIs (13) |
| 7 | `uk/co/screamingfrog/seospider/scheduler/d/` | caution | 531 | 28 | JNI | Hash iteration order (4); String offsets and slicing (1) |
| 7 | `uk/co/screamingfrog/seospider/u/a/a/` | caution | 735 | 28 | JNI | Dynamic typing (22); Integer width and overflow (21) |
| 7 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/` | caution | 650 | 27 | JNI | String offsets and slicing (1); Callback-shaped APIs (49) |
| 7 | `uk/co/screamingfrog/seospider/ui/o/` | caution | 756 | 25 | JNI | Callback-shaped APIs (36); Dynamic typing (17) |
| 7 | `uk/co/screamingfrog/utils/oauth/` | caution | 311 | 25 | JNI | Dynamic typing (11); Callback-shaped APIs (11) |
| 7 | `uk/co/screamingfrog/seospider/av/` | caution | 880 | 23 | JNI | String offsets and slicing (1); Class inheritance (26) |
| 7 | `seo/spider/f/` | caution | 940 | 17 | JNI | String offsets and slicing (14); Hash iteration order (2) |
| 7 | `seo/spider/spider/a/` | caution | 528 | 17 | JNI | String offsets and slicing (10); Hash iteration order (2) |
| 7 | `uk/co/screamingfrog/utils/bg/f/f/` | caution | 366 | 17 | JNI | Callback-shaped APIs (18); Null references (8) |
| 7 | `uk/co/screamingfrog/seospider/api/inspection/` | caution | 809 | 16 | JNI | String offsets and slicing (4); Callback-shaped APIs (117) |
| 7 | `uk/co/screamingfrog/seospider/at/` | caution | 687 | 13 | JNI | Hash iteration order (9); Callback-shaped APIs (28) |
| 7 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/visual/c/` | caution | 608 | 13 | JNI | Callback-shaped APIs (33); Dynamic typing (19) |
| 7 | `uk/co/screamingfrog/seospider/ui/crawl_config/c/` | caution | 575 | 12 | JNI | Callback-shaped APIs (31); Dynamic typing (12) |
| 7 | `uk/co/screamingfrog/seospider/ui/crawl_config/c/b/b/` | caution | 768 | 11 | JNI | String offsets and slicing (2); Callback-shaped APIs (47) |
| 7 | `uk/co/screamingfrog/seospider/ui/a/` | caution | 698 | 9 | JNI | Regex features the `regex` crate lacks (2); Regexes built at runtime (1) |
| 7 | `uk/co/screamingfrog/seospider/storage/a/` | caution | 948 | 7 | JNI | Hash iteration order (21); Callback-shaped APIs (44) |
| 7 | `uk/co/screamingfrog/utils/bg/f/d/` | caution | 654 | 7 | JNI | String offsets and slicing (4); Callback-shaped APIs (27) |
| 7 | `uk/co/screamingfrog/seospider/n/c/` | caution | 1319 | 3 | JNI | Callback-shaped APIs (76); Reflection and prototypes (40) |
| 7 | `uk/co/screamingfrog/seospider/ax/` | caution | 941 | 2 | JNI | Hash iteration order (4); Dynamic typing (38) |
| 7 | `uk/co/screamingfrog/ui/b/a/` | caution | 712 | 2 | JNI | Callback-shaped APIs (46); Class inheritance (30) |
| 7 | `uk/co/screamingfrog/utils/d/` | caution | 912 | 1 | JNI | Regex features the `regex` crate lacks (3); Callback-shaped APIs (21) |
| 7 | `seo/spider/h/` | caution | 621 | 0 | JNI | String offsets and slicing (38); Regex features the `regex` crate lacks (4) |
| 7 | `seo/spider/spider/b/a/` | caution | 2830 | 0 | JNI | Hash iteration order (4); String offsets and slicing (2) |
| 7 | `seo/spider/ui/j/` | caution | 8801 | 0 | JNI | Callback-shaped APIs (131); Dynamic typing (85) |
| 7 | `seo/spider/ui/m/` | caution | 884 | 0 | JNI | Callback-shaped APIs (43); Dynamic typing (27) |
| 7 | `uk/co/screamingfrog/seospider/ad/` | caution | 1224 | 0 | JNI | Hash iteration order (13); Callback-shaped APIs (50) |
| 7 | `uk/co/screamingfrog/seospider/ag/` | caution | 705 | 0 | JNI | Hash iteration order (13); String offsets and slicing (6) |
| 7 | `uk/co/screamingfrog/seospider/d/` | caution | 1358 | 0 | JNI | String offsets and slicing (11); Regex features the `regex` crate lacks (1) |
| 7 | `uk/co/screamingfrog/seospider/l/` | caution | 2981 | 0 | JNI | Hash iteration order (5); String offsets and slicing (1) |
| 7 | `uk/co/screamingfrog/seospider/mcp/a/` | caution | 4908 | 0 | JNI | String offsets and slicing (11); Regex features the `regex` crate lacks (5) |
| 7 | `uk/co/screamingfrog/seospider/mcp/a/a/` | caution | 2671 | 0 | JNI | Dynamic typing (102); Reflection and prototypes (78) |
| 7 | `uk/co/screamingfrog/seospider/p/` | caution | 1673 | 0 | JNI | String offsets and slicing (4); Callback-shaped APIs (43) |
| 7 | `uk/co/screamingfrog/seospider/scheduler/c/` | caution | 2088 | 0 | JNI | String offsets and slicing (1); Callback-shaped APIs (142) |
| 7 | `uk/co/screamingfrog/seospider/ui/crawl_config/a/` | caution | 3483 | 0 | JNI | String offsets and slicing (2); Callback-shaped APIs (238) |
| 7 | `uk/co/screamingfrog/seospider/ui/crawl_config/n/` | caution | 1929 | 0 | JNI | Regexes built at runtime (4); Regex features the `regex` crate lacks (2) |
| 7 | `uk/co/screamingfrog/seospider/ui/l/` | caution | 1286 | 0 | JNI | String offsets and slicing (10); Hash iteration order (7) |
| 7 | `uk/co/screamingfrog/seospider/ui/r/` | caution | 1496 | 0 | JNI | String offsets and slicing (8); Hash iteration order (2) |
| 7 | `uk/co/screamingfrog/seospider/x/a/` | caution | 1246 | 0 | JNI | Hash iteration order (12); String offsets and slicing (10) |
| 7 | `uk/co/screamingfrog/ui/a/` | caution | 3178 | 0 | JNI | String offsets and slicing (1); Callback-shaped APIs (260) |
| 7 | `uk/co/screamingfrog/ui/crawloverview/` | caution | 2852 | 0 | JNI | String offsets and slicing (2); Hash iteration order (2) |
| 7 | `uk/co/screamingfrog/ui/crawloverview/d/` | caution | 1459 | 0 | JNI | Callback-shaped APIs (136); Dynamic typing (92) |
| 7 | `uk/co/screamingfrog/utils/ap/a/` | caution | 1162 | 0 | JNI | String offsets and slicing (38); Regex features the `regex` crate lacks (6) |
| 7 | `uk/co/screamingfrog/utils/bg/d/` | caution | 1417 | 0 | JNI | String offsets and slicing (4); Callback-shaped APIs (117) |
| 7 | `uk/co/screamingfrog/utils/bg/e/` | caution | 1539 | 0 | JNI | Hash iteration order (5); Callback-shaped APIs (86) |
| 7 | `uk/co/screamingfrog/utils/bg/f/k/` | caution | 768 | 0 | JNI | String offsets and slicing (2); Hash iteration order (2) |
| 7 | `uk/co/screamingfrog/utils/bg/m/a/` | caution | 715 | 0 | JNI | Hash iteration order (2); String offsets and slicing (1) |
| 7 | `uk/co/screamingfrog/utils/g/b/b/` | caution | 1232 | 0 | JNI | Regex features the `regex` crate lacks (1); Regexes built at runtime (1) |
| 8 | `uk/co/screamingfrog/seospider/b/a/` | caution | 42 | 97 | JNI | Class inheritance (1) |
| 8 | `uk/co/screamingfrog/ui/` | ready | 171 | 96 | JNI | - |
| 8 | `uk/co/screamingfrog/seospider/j/` | caution | 143 | 90 | JNI | Callback-shaped APIs (7) |
| 8 | `seo/spider/google/a/` | caution | 63 | 89 | JNI | Dynamic typing (1); Callback-shaped APIs (1) |
| 8 | `uk/co/screamingfrog/seospider/scheduler/c/a/b/` | caution | 42 | 88 | JNI | Dynamic typing (1); Class inheritance (1) |
| 8 | `uk/co/screamingfrog/seospider/n/a/` | caution | 150 | 86 | JNI | Callback-shaped APIs (13); Dynamic typing (1) |
| 8 | `uk/co/screamingfrog/seospider/data/d/` | caution | 103 | 84 | JNI | Reflection and prototypes (4); Dynamic typing (3) |
| 8 | `uk/co/screamingfrog/seospider/network/` | ready | 98 | 84 | JNI | Hash iteration order (2); Callback-shaped APIs (4) |
| 8 | `uk/co/screamingfrog/utils/bg/g/` | ready | 67 | 84 | JNI | Callback-shaped APIs (4); Dynamic typing (2) |
| 8 | `uk/co/screamingfrog/seospider/ui/m/` | ready | 102 | 81 | JNI | Callback-shaped APIs (10); Class inheritance (4) |
| 8 | `uk/co/screamingfrog/utils/bg/j/a/` | ready | 42 | 81 | JNI | Callback-shaped APIs (3); Dynamic typing (1) |
| 8 | `uk/co/screamingfrog/seospider/scheduler/c/a/f/` | caution | 63 | 80 | JNI | Dynamic typing (3); Reflection and prototypes (3) |
| 8 | `uk/co/screamingfrog/utils/be/` | ready | 98 | 79 | JNI | Concurrency (2); Dynamic typing (1) |
| 8 | `uk/co/screamingfrog/seospider/structured/data/a/a/` | caution | 79 | 78 | JNI | Hash iteration order (2); Dynamic typing (3) |
| 8 | `uk/co/screamingfrog/seospider/u/` | caution | 147 | 78 | JNI | Dynamic typing (4); Callback-shaped APIs (3) |
| 8 | `uk/co/screamingfrog/seospider/scheduler/c/a/d/` | caution | 65 | 77 | JNI | Dynamic typing (3); Reflection and prototypes (3) |
| 8 | `uk/co/screamingfrog/seospider/scheduler/c/a/e/` | caution | 64 | 77 | JNI | Dynamic typing (3); Reflection and prototypes (3) |
| 8 | `uk/co/screamingfrog/seospider/h/` | caution | 119 | 76 | JNI | Callback-shaped APIs (9); Dynamic typing (7) |
| 8 | `uk/co/screamingfrog/seospider/aw/b/` | ready | 377 | 74 | JNI | Callback-shaped APIs (13); Class inheritance (6) |
| 8 | `uk/co/screamingfrog/seospider/scheduler/c/a/a/` | caution | 65 | 72 | JNI | Dynamic typing (4); Reflection and prototypes (3) |
| 8 | `seo/spider/ui/b/` | ready | 122 | 68 | JNI | Dynamic typing (10); Null references (6) |
| 8 | `uk/co/screamingfrog/utils/z/` | caution | 175 | 68 | JNI | String offsets and slicing (2); Callback-shaped APIs (5) |
| 8 | `uk/co/screamingfrog/seospider/am/` | caution | 520 | 67 | JNI | Callback-shaped APIs (198); Null references (3) |
| 8 | `uk/co/screamingfrog/seospider/x/c/` | caution | 330 | 64 | JNI | Dynamic typing (28); Null references (13) |
| 8 | `uk/co/screamingfrog/seospider/api/ollama/` | caution | 511 | 62 | JNI | Dynamic typing (23); Class inheritance (7) |
| 8 | `uk/co/screamingfrog/seospider/api/b/` | caution | 285 | 61 | JNI | Null references (5); Callback-shaped APIs (4) |
| 8 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/visual/helpers/` | ready | 171 | 61 | JNI | Regex features the `regex` crate lacks (2); Callback-shaped APIs (5) |
| 8 | `uk/co/screamingfrog/seospider/b/` | ready | 452 | 59 | JNI | Class inheritance (9); Dynamic typing (8) |
| 8 | `uk/co/screamingfrog/seospider/u/a/` | caution | 271 | 58 | JNI | Regex features the `regex` crate lacks (1); Null references (11) |
| 8 | `uk/co/screamingfrog/seospider/q/` | caution | 300 | 51 | JNI | Hash iteration order (2); Dynamic typing (8) |
| 8 | `uk/co/screamingfrog/seospider/ui/crawl_config/c/b/c/` | ready | 302 | 51 | JNI | Callback-shaped APIs (13); Dynamic typing (10) |
| 8 | `uk/co/screamingfrog/seospider/api/anthropic/` | caution | 619 | 49 | JNI | Callback-shaped APIs (32); Dynamic typing (19) |
| 8 | `uk/co/screamingfrog/seospider/n/d/` | caution | 425 | 42 | JNI | Null references (31); Class inheritance (7) |
| 8 | `uk/co/screamingfrog/seospider/api/gemini/` | caution | 878 | 38 | JNI | Dynamic typing (45); Callback-shaped APIs (14) |
| 8 | `uk/co/screamingfrog/seospider/ui/g/` | caution | 486 | 36 | JNI | Callback-shaped APIs (37); Dynamic typing (6) |
| 8 | `uk/co/screamingfrog/seospider/a/a/` | caution | 283 | 34 | JNI | Hash iteration order (2); Dynamic typing (39) |
| 8 | `uk/co/screamingfrog/seospider/ui/crawl_config/o/` | caution | 543 | 31 | JNI | Callback-shaped APIs (34); Dynamic typing (18) |
| 8 | `uk/co/screamingfrog/seospider/n/` | caution | 575 | 29 | JNI | Hash iteration order (3); Dynamic typing (13) |
| 8 | `seo/spider/ui/f/` | caution | 616 | 28 | JNI | Hash iteration order (2); Callback-shaped APIs (70) |
| 8 | `uk/co/screamingfrog/seospider/ui/crawl_config/k/` | caution | 610 | 26 | JNI | Callback-shaped APIs (42); Dynamic typing (18) |
| 8 | `uk/co/screamingfrog/seospider/aw/a/` | caution | 890 | 22 | JNI | Hash iteration order (9); Callback-shaped APIs (19) |
| 8 | `seo/spider/ui/d/` | caution | 764 | 21 | JNI | Null references (46); Dynamic typing (44) |
| 8 | `uk/co/screamingfrog/seospider/ui/crawl_config/c/a/` | caution | 426 | 21 | JNI | Callback-shaped APIs (29); Dynamic typing (24) |
| 8 | `uk/co/screamingfrog/ui/crawloverview/c/` | caution | 636 | 21 | JNI | Callback-shaped APIs (27); Dynamic typing (21) |
| 8 | `uk/co/screamingfrog/seospider/` | blocked | 383 | 20 | JNI | String offsets and slicing (4); Regex features the `regex` crate lacks (4) |
| 8 | `uk/co/screamingfrog/seospider/ay/` | caution | 444 | 20 | JNI | String offsets and slicing (20); Regex features the `regex` crate lacks (3) |
| 8 | `uk/co/screamingfrog/seospider/ap/` | caution | 693 | 14 | JNI | Hash iteration order (4); Callback-shaped APIs (47) |
| 8 | `uk/co/screamingfrog/seospider/ui/crawl_config/d/` | caution | 690 | 13 | JNI | Callback-shaped APIs (42); Dynamic typing (22) |
| 8 | `seo/spider/ui/dashboard/model/` | caution | 1109 | 12 | JNI | Dynamic typing (53); Reflection and prototypes (45) |
| 8 | `seo/spider/spider/b/a/a/` | caution | 554 | 11 | JNI | Hash iteration order (4); String offsets and slicing (2) |
| 8 | `uk/co/screamingfrog/seospider/api/openai/` | caution | 843 | 11 | JNI | String offsets and slicing (4); Regex features the `regex` crate lacks (3) |
| 8 | `uk/co/screamingfrog/seospider/ui/crawl_config/` | caution | 645 | 7 | JNI | Hash iteration order (3); Callback-shaped APIs (30) |
| 8 | `seo/spider/ui/h/` | caution | 733 | 5 | JNI | String offsets and slicing (2); Hash iteration order (2) |
| 8 | `seo/spider/ui/l/a/` | caution | 775 | 5 | JNI | Regex features the `regex` crate lacks (1); Callback-shaped APIs (49) |
| 8 | `uk/co/screamingfrog/seospider/ui/crawl_config/l/` | caution | 627 | 4 | JNI | String offsets and slicing (2); Regex features the `regex` crate lacks (2) |
| 8 | `uk/co/screamingfrog/seospider/au/` | caution | 1227 | 0 | JNI | Hash iteration order (8); Regexes built at runtime (2) |
| 8 | `uk/co/screamingfrog/seospider/e/` | caution | 2832 | 0 | JNI | String offsets and slicing (5); Hash iteration order (4) |
| 8 | `uk/co/screamingfrog/seospider/languagetool/` | caution | 1111 | 0 | JNI | String offsets and slicing (36); Hash iteration order (2) |
| 8 | `uk/co/screamingfrog/seospider/mcp/` | blocked | 1223 | 0 | JNI | Hash iteration order (2); Null references (36) |
| 8 | `uk/co/screamingfrog/seospider/t/` | caution | 842 | 0 | JNI | String offsets and slicing (6); Hash iteration order (3) |
| 8 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/b/` | caution | 1239 | 0 | JNI | Callback-shaped APIs (96); Dynamic typing (25) |
| 8 | `uk/co/screamingfrog/seospider/ui/p/` | caution | 1757 | 0 | JNI | Callback-shaped APIs (72); Dynamic typing (60) |
| 8 | `uk/co/screamingfrog/seospider/ui/q/c/` | caution | 1078 | 0 | JNI | Hash iteration order (2); Callback-shaped APIs (45) |
| 8 | `uk/co/screamingfrog/seospider/w/` | caution | 1522 | 0 | JNI | String offsets and slicing (5); Callback-shaped APIs (73) |
| 8 | `uk/co/screamingfrog/ui/crawloverview/a/` | caution | 1707 | 0 | JNI | String offsets and slicing (1); Callback-shaped APIs (137) |
| 8 | `uk/co/screamingfrog/ui/crawloverview/e/` | caution | 1812 | 0 | JNI | Hash iteration order (4); Callback-shaped APIs (123) |
| 9 | `uk/co/screamingfrog/seospider/ui/q/a/` | ready | 6 | 94 | JNI | - |
| 9 | `seo/spider/c/` | ready | 255 | 90 | JNI | Global and app state (1) |
| 9 | `uk/co/screamingfrog/utils/bd/` | caution | 105 | 87 | JNI | Callback-shaped APIs (1); Concurrency (1) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/` | ready | 35 | 86 | JNI | Class inheritance (2); Null references (2) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/m/` | ready | 85 | 81 | JNI | Callback-shaped APIs (9); Class inheritance (1) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/b/` | ready | 65 | 76 | JNI | Callback-shaped APIs (7); Dynamic typing (3) |
| 9 | `uk/co/screamingfrog/seospider/af/` | caution | 126 | 74 | JNI | Dynamic typing (3); Class inheritance (2) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/e/` | ready | 122 | 72 | JNI | Callback-shaped APIs (5); Dynamic typing (2) |
| 9 | `uk/co/screamingfrog/seospider/z/` | caution | 316 | 65 | JNI | Callback-shaped APIs (15); Null references (6) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/f/` | ready | 180 | 64 | JNI | Callback-shaped APIs (16); Dynamic typing (3) |
| 9 | `uk/co/screamingfrog/seospider/g/` | caution | 244 | 61 | JNI | Dynamic typing (9); Callback-shaped APIs (8) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/p/` | ready | 221 | 57 | JNI | Regex features the `regex` crate lacks (1); Dynamic typing (4) |
| 9 | `uk/co/screamingfrog/seospider/f/a/` | ready | 649 | 56 | JNI | Callback-shaped APIs (13); Class inheritance (10) |
| 9 | `uk/co/screamingfrog/seospider/as/` | caution | 412 | 52 | JNI | Hash iteration order (2); Callback-shaped APIs (25) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/g/a/` | ready | 324 | 52 | JNI | Callback-shaped APIs (20); Class inheritance (6) |
| 9 | `uk/co/screamingfrog/seospider/m/` | caution | 318 | 51 | JNI | Callback-shaped APIs (18); Concurrency (9) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/a/` | caution | 283 | 50 | JNI | Callback-shaped APIs (24); Dynamic typing (7) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/c/` | ready | 266 | 50 | JNI | Callback-shaped APIs (18); Dynamic typing (10) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/c/d/` | caution | 182 | 49 | JNI | Callback-shaped APIs (13); Dynamic typing (6) |
| 9 | `uk/co/screamingfrog/seospider/scheduler/history/` | caution | 394 | 47 | JNI | Hash iteration order (2); Regex features the `regex` crate lacks (1) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/c/e/` | caution | 234 | 44 | JNI | Callback-shaped APIs (17); Dynamic typing (12) |
| 9 | `uk/co/screamingfrog/seospider/aj/` | caution | 651 | 42 | JNI | Dynamic typing (23); Reflection and prototypes (12) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/c/c/` | caution | 241 | 42 | JNI | Callback-shaped APIs (27); Dynamic typing (9) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/i/` | caution | 446 | 41 | JNI | Callback-shaped APIs (31); Dynamic typing (19) |
| 9 | `seo/spider/ui/dashboard/persist/` | caution | 465 | 40 | JNI | Hash iteration order (5); Callback-shaped APIs (28) |
| 9 | `uk/co/screamingfrog/seospider/j/a/` | caution | 593 | 40 | JNI | Class inheritance (11); Callback-shaped APIs (9) |
| 9 | `uk/co/screamingfrog/ui/crawloverview/f/` | caution | 382 | 40 | JNI | Callback-shaped APIs (30); Dynamic typing (10) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/visual/a/` | caution | 486 | 37 | JNI | Callback-shaped APIs (28); Dynamic typing (5) |
| 9 | `uk/co/screamingfrog/seospider/e/c/` | caution | 903 | 33 | JNI | String offsets and slicing (2); Class inheritance (28) |
| 9 | `uk/co/screamingfrog/seospider/e/d/` | caution | 853 | 32 | JNI | String offsets and slicing (3); Class inheritance (25) |
| 9 | `seo/spider/ui/a/` | caution | 433 | 29 | JNI | Hash iteration order (2); Callback-shaped APIs (30) |
| 9 | `uk/co/screamingfrog/seospider/e/b/` | caution | 636 | 26 | JNI | Hash iteration order (4); Callback-shaped APIs (29) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/d/` | caution | 591 | 20 | JNI | Regexes built at runtime (3); Dynamic typing (43) |
| 9 | `seo/spider/spider/b/` | caution | 721 | 18 | JNI | Hash iteration order (2); Callback-shaped APIs (51) |
| 9 | `uk/co/screamingfrog/seospider/ui/crawl_config/l/a/` | caution | 909 | 16 | JNI | String offsets and slicing (3); Hash iteration order (3) |
| 9 | `seo/spider/ui/dashboard/a/` | caution | 805 | 14 | JNI | Dynamic typing (59); Callback-shaped APIs (58) |
| 9 | `seo/spider/ui/dashboard/` | caution | 2781 | 0 | JNI | String offsets and slicing (3); Hash iteration order (2) |
| 9 | `uk/co/screamingfrog/ui/crawloverview/d/a/` | caution | 685 | 0 | JNI | Hash iteration order (4); Callback-shaped APIs (60) |
| 10 | `uk/co/screamingfrog/seospider/f/b/` | ready | 8 | 98 | JNI | Class inheritance (1) |
| 10 | `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/visual/` | ready | 48 | 88 | JNI | Class inheritance (2) |
| 10 | `uk/co/screamingfrog/seospider/aw/c/` | ready | 229 | 78 | JNI | Callback-shaped APIs (11); Class inheritance (4) |
| 10 | `uk/co/screamingfrog/seospider/e/a/` | caution | 110 | 77 | JNI | Hash iteration order (4); Dynamic typing (2) |
| 10 | `uk/co/screamingfrog/seospider/ui/` | caution | 389 | 39 | JNI | Callback-shaped APIs (27); Dynamic typing (5) |
| 10 | `uk/co/screamingfrog/seospider/ui/q/` | caution | 434 | 38 | JNI | Callback-shaped APIs (14); Dynamic typing (13) |
| 10 | `uk/co/screamingfrog/seospider/exports/` | caution | 1265 | 0 | JNI | String offsets and slicing (20); Regex features the `regex` crate lacks (2) |
| 11 | `uk/co/screamingfrog/seospider/ui/h/` | caution | 961 | 6 | JNI | String offsets and slicing (2); Callback-shaped APIs (43) |

## Maven dependencies

| Package | Units | Rust | Fit | Note |
| --- | ---: | --- | --- | --- |
| `org.springframework` | 2 | axum | none | a framework is an application rewrite, not a port |
| `javafx.scene` | 150 | ? | unknown |  |
| `javafx.beans` | 114 | ? | unknown |  |
| `javafx.geometry` | 85 | ? | unknown |  |
| `javafx.collections` | 84 | ? | unknown |  |
| `javafx.stage` | 81 | ? | unknown |  |
| `org.controlsfx` | 81 | ? | unknown |  |
| `javafx.application` | 74 | ? | unknown |  |
| `org.apache` | 33 | ? | unknown |  |
| `javafx.util` | 32 | ? | unknown |  |
| `javafx.event` | 28 | ? | unknown |  |
| `org.jsoup` | 18 | ? | unknown |  |
| `javafx.concurrent` | 16 | ? | unknown |  |
| `com.google` | 15 | ? | unknown |  |
| `javafx.animation` | 15 | ? | unknown |  |
| `com.hubspot` | 13 | ? | unknown |  |
| `org.w3c` | 12 | ? | unknown |  |
| `jakarta.validation` | 9 | ? | unknown |  |
| `javafx.css` | 9 | ? | unknown |  |
| `com.nimbusds` | 6 | ? | unknown |  |
| `javafx.netscape` | 5 | ? | unknown |  |
| `org.antlr` | 5 | ? | unknown |  |
| `uk.co` | 5 | ? | unknown |  |
| `com.github` | 3 | ? | unknown |  |
| `com.microsoft` | 3 | ? | unknown |  |
| `net.sf` | 3 | ? | unknown |  |
| `org.jetbrains` | 3 | ? | unknown |  |
| `au.com` | 2 | ? | unknown |  |
| `com.helger` | 2 | ? | unknown |  |
| `impl.org` | 2 | ? | unknown |  |
| `io.modelcontextprotocol` | 2 | ? | unknown |  |
| `org.codelibs` | 2 | ? | unknown |  |
| `org.sqlite` | 2 | ? | unknown |  |
| `org.xml` | 2 | ? | unknown |  |
| `reactor.core` | 2 | ? | unknown |  |
| `tools.jackson` | 2 | ? | unknown |  |
| `com.apicatalog` | 1 | ? | unknown |  |
| `de.jangassen` | 1 | ? | unknown |  |
| `jakarta.json` | 1 | ? | unknown |  |
| `jakarta.mail` | 1 | ? | unknown |  |
| `jakarta.servlet` | 1 | ? | unknown |  |
| `javafx.embed` | 1 | ? | unknown |  |
| `org.brotli` | 1 | ? | unknown |  |
| `org.commonmark` | 1 | ? | unknown |  |
| `org.json` | 1 | ? | unknown |  |
| `org.languagetool` | 1 | ? | unknown |  |
| `org.netpreserve` | 1 | ? | unknown |  |
| `org.nibor` | 1 | ? | unknown |  |
| `org.reactfx` | 1 | ? | unknown |  |
| `org.semarglproject` | 1 | ? | unknown |  |
| `org.topbraid` | 1 | ? | unknown |  |
| `org.apache.commons` | 206 | std, itertools | partial |  |
| `com.google.common` | 37 | std, itertools, indexmap | partial | Guava spans many crates |
| `com.ibm.icu` | 2 | icu | partial |  |
| `org.apache.logging` | 264 | tracing | good |  |
| `com.google.gson` | 68 | serde_json | good |  |
| `com.fasterxml.jackson` | 37 | serde_json | good |  |

## Blocked

- `uk/co/screamingfrog/seospider/`: `org.springframework` has no Rust equivalent.
- `uk/co/screamingfrog/seospider/mcp/`: `org.springframework` has no Rust equivalent.

## Risk guide

- **String offsets and slicing** (High): Rust slices strings at UTF-8 byte offsets that fall on character boundaries. Convert offsets from the source's indexing units as needed and test with non-ASCII text.
- **Regex features the `regex` crate lacks** (High): Lookaround, backreferences and the `y` flag are not in the `regex` crate. Use `fancy-regex` for those patterns, or rewrite them, and test them on non-ASCII text: `\w`, `\b` and case-insensitive matching differ between engines even where a pattern compiles. JS `/i` without `u` never matches a non-ASCII letter to an ASCII one, Rust `(?i)` does (`ſ` matches `s`, the Kelvin sign `K` matches `k`): write `(?i-u)` or compare with `eq_ignore_ascii_case`.
- **Regexes built at runtime** (High): Patterns come from data or config, in the original language's regex syntax. Rust regex syntax differs, so user-visible behavior can change. Pin it with tests on real patterns.
- **Dynamic typing** (Medium): Values whose shape is checked at runtime need an explicit Rust enum or `serde_json::Value`.
- **Exceptions** (Low): Represent source exceptions with `Result`. Preserve the original exception type and message when errors cross the bridge.
- **Class inheritance** (Medium): Class hierarchies become traits plus composition; `instanceof` checks become enums.
- **Reflection and prototypes** (Medium): Proxy, Reflect, Symbol and prototype tricks need a redesign, not a translation.
- **Callback-shaped APIs** (Medium): Function-typed parameters and methods cross the bridge on every call. Keep boundaries coarse: pass data in, get data out.
- **Integer width and overflow** (Medium): Python ints never overflow; C, Go and Java ints wrap or are undefined on overflow. Pick i64, i128 or a bignum crate deliberately, and use wrapping_* where the source wraps.
- **Division and modulo** (Medium): Python `//` and `%` floor toward negative infinity (the remainder takes the sign of the divisor); Rust `/` and `%` truncate. `div_euclid` and `rem_euclid` equal the floor forms only for a positive divisor (`7.div_euclid(-2)` is -3, Python's `7 // -2` is -4): write `q = a / b; if a % b != 0 && (a < 0) != (b < 0) { q - 1 }` and `r = a % b; if r != 0 && (r < 0) != (b < 0) { r + b }`, and record negative divisors. C division by zero is undefined.
- **Hash iteration order** (High): Set and map iteration order comes from the source language's hash function. A port cannot reproduce it: sort before output, or make the order part of the contract.
- **Concurrency** (Medium): Threads, goroutines and locks need a design in Rust (channels, Send/Sync), not a line-by-line translation; keep concurrency in the caller where possible.
- **Null references** (Medium): Any reference may be null in the source: decide per parameter whether it is `Option` and what null means, instead of mapping every value to `Option`.
- **Clock and random numbers** (Low): Results that depend on the time or on random numbers differ on every run, so a plain recording cannot pin them down. Record with `record --pin-clock` (TS/JS with the napi bridge, Python): `Date.now()`, `new Date()` and `Math.random` (`time.time`, `datetime.now` and `random`) then return fixed values during record, diff and gate, and the port reads the same ones from `src/port/pinned.rs` (`now_ms()`, `random()`, a documented mulberry32). Or pass the time and the seed in as parameters.
- **State outside the arguments (globals, environment)** (Medium): A function that reads or changes a module, package or global variable, or reads the environment, does not depend on its arguments alone: a port owns a second copy of the variable (other code of the source module no longer sees its changes) and a recording holds this machine's value. `bridge` keeps such an export in the source language; port it together with the state, or pass the state in as a parameter.
- **Global and app state** (Medium): The result depends on state the running app owns: a singleton reached through a static accessor (`LocaleManager.instance()`, `getInstance()`) or a static field that changes. A port has no such state to read, so `bridge` keeps a function that reads it, directly or through the unit's other functions, in the original. Port the pure part with that state as parameters (the locale, the visitor id) and leave the read in the caller.

## Whole app

Shape: **server**.

| Entry point | Kind | Found from |
| --- | --- | --- |
| `uk/co/screamingfrog/seospider/SeoSpider.java` | cli | `public static void main(` at uk/co/screamingfrog/seospider/SeoSpider.java:34 |
| `uk/co/screamingfrog/util/b/id1595569444.java` | server | `HttpServer.create` at uk/co/screamingfrog/util/b/id1595569444.java:52 |
| `uk/co/screamingfrog/utils/be/a/a/id704034140.java` | server | `HttpServer.create` at uk/co/screamingfrog/utils/be/a/a/id704034140.java:33 |

### Every dependency

| Dependency | Declared | Used by | Rust | Fit | Note |
| --- | --- | --- | --- | --- | --- |
| `org.springframework` | no | 2 | axum | none | a framework is an application rewrite, not a port |
| `javafx.scene` | no | 150 | ? | unknown |  |
| `javafx.beans` | no | 114 | ? | unknown |  |
| `javafx.geometry` | no | 85 | ? | unknown |  |
| `javafx.collections` | no | 84 | ? | unknown |  |
| `javafx.stage` | no | 81 | ? | unknown |  |
| `org.controlsfx` | no | 81 | ? | unknown |  |
| `javafx.application` | no | 74 | ? | unknown |  |
| `org.apache` | no | 33 | ? | unknown |  |
| `javafx.util` | no | 32 | ? | unknown |  |
| `javafx.event` | no | 28 | ? | unknown |  |
| `org.jsoup` | no | 18 | ? | unknown |  |
| `javafx.concurrent` | no | 16 | ? | unknown |  |
| `com.google` | no | 15 | ? | unknown |  |
| `javafx.animation` | no | 15 | ? | unknown |  |
| `com.hubspot` | no | 13 | ? | unknown |  |
| `org.w3c` | no | 12 | ? | unknown |  |
| `jakarta.validation` | no | 9 | ? | unknown |  |
| `javafx.css` | no | 9 | ? | unknown |  |
| `com.nimbusds` | no | 6 | ? | unknown |  |
| `javafx.netscape` | no | 5 | ? | unknown |  |
| `org.antlr` | no | 5 | ? | unknown |  |
| `uk.co` | no | 5 | ? | unknown |  |
| `com.github` | no | 3 | ? | unknown |  |
| `com.microsoft` | no | 3 | ? | unknown |  |
| `net.sf` | no | 3 | ? | unknown |  |
| `org.jetbrains` | no | 3 | ? | unknown |  |
| `au.com` | no | 2 | ? | unknown |  |
| `com.helger` | no | 2 | ? | unknown |  |
| `impl.org` | no | 2 | ? | unknown |  |
| `io.modelcontextprotocol` | no | 2 | ? | unknown |  |
| `org.codelibs` | no | 2 | ? | unknown |  |
| `org.sqlite` | no | 2 | ? | unknown |  |
| `org.xml` | no | 2 | ? | unknown |  |
| `reactor.core` | no | 2 | ? | unknown |  |
| `tools.jackson` | no | 2 | ? | unknown |  |
| `com.apicatalog` | no | 1 | ? | unknown |  |
| `de.jangassen` | no | 1 | ? | unknown |  |
| `jakarta.json` | no | 1 | ? | unknown |  |
| `jakarta.mail` | no | 1 | ? | unknown |  |
| `jakarta.servlet` | no | 1 | ? | unknown |  |
| `javafx.embed` | no | 1 | ? | unknown |  |
| `org.brotli` | no | 1 | ? | unknown |  |
| `org.commonmark` | no | 1 | ? | unknown |  |
| `org.json` | no | 1 | ? | unknown |  |
| `org.languagetool` | no | 1 | ? | unknown |  |
| `org.netpreserve` | no | 1 | ? | unknown |  |
| `org.nibor` | no | 1 | ? | unknown |  |
| `org.reactfx` | no | 1 | ? | unknown |  |
| `org.semarglproject` | no | 1 | ? | unknown |  |
| `org.topbraid` | no | 1 | ? | unknown |  |
| `org.apache.commons` | no | 206 | std, itertools | partial |  |
| `com.google.common` | no | 37 | std, itertools, indexmap | partial | Guava spans many crates |
| `com.ibm.icu` | no | 2 | icu | partial |  |
| `org.apache.logging` | no | 264 | tracing | good |  |
| `com.fasterxml.jackson` (also `com.google.gson`) | no | 101 | serde_json | good |  |

### Pieces, in port order

- wave 0: `seo/spider/d/` (50 lines)
- wave 0: `seo/spider/g/` (15 lines)
- wave 0: `uk/co/screamingfrog/seospider/aa/` (23 lines)
- wave 0: `uk/co/screamingfrog/seospider/ab/` (12 lines)
- wave 0: `uk/co/screamingfrog/seospider/api/c/b/b/` (203 lines)
- wave 0: `uk/co/screamingfrog/seospider/api/c/b/c/` (494 lines)
- wave 0: `uk/co/screamingfrog/seospider/api/ga4/d/` (135 lines)
- wave 0: `uk/co/screamingfrog/seospider/api/ga4/dimensions/` (127 lines)
- wave 0: `uk/co/screamingfrog/seospider/api/majestic/a/` (563 lines)
- wave 0: `uk/co/screamingfrog/seospider/api/pagespeed/b/` (173 lines)
- wave 0: `uk/co/screamingfrog/seospider/api/pagespeed/b/a/` (375 lines)
- wave 0: `uk/co/screamingfrog/seospider/api/pagespeed/json/a/a/a/` (2970 lines)
- wave 0: `uk/co/screamingfrog/seospider/api/pagespeed/json/a/b/` (115 lines)
- wave 0: `uk/co/screamingfrog/seospider/api/pagespeed/json/b/` (118 lines)
- wave 0: `uk/co/screamingfrog/seospider/aq/a/a/` (416 lines)
- wave 0: `uk/co/screamingfrog/seospider/network/httpclient/` (99 lines)
- wave 0: `uk/co/screamingfrog/seospider/r/` (55 lines)
- wave 0: `uk/co/screamingfrog/seospider/scheduler/history/events/` (185 lines)
- wave 0: `uk/co/screamingfrog/seospider/structured/data/b/` (32 lines)
- wave 0: `uk/co/screamingfrog/seospider/structured/data/b/a/` (377 lines)
- wave 0: `uk/co/screamingfrog/seospider/structured/data/b/b/` (1121 lines)
- wave 0: `uk/co/screamingfrog/seospider/structured/data/b/c/` (245 lines)
- wave 0: `uk/co/screamingfrog/seospider/u/a/e/` (74 lines)
- wave 0: `uk/co/screamingfrog/seospider/x/b/` (1080 lines)
- wave 0: `uk/co/screamingfrog/seospider/y/` (147 lines)
- wave 0: `uk/co/screamingfrog/util/b/` (216 lines)
- wave 0: `uk/co/screamingfrog/util/iso/` (780 lines)
- wave 0: `uk/co/screamingfrog/utils/aa/` (30 lines)
- wave 0: `uk/co/screamingfrog/utils/ac/` (56 lines)
- wave 0: `uk/co/screamingfrog/utils/af/` (38 lines)
- wave 0: `uk/co/screamingfrog/utils/ah/` (439 lines)
- wave 0: `uk/co/screamingfrog/utils/al/` (360 lines)
- wave 0: `uk/co/screamingfrog/utils/al/a/` (37 lines)
- wave 0: `uk/co/screamingfrog/utils/an/` (33 lines)
- wave 0: `uk/co/screamingfrog/utils/ao/` (16 lines)
- wave 0: `uk/co/screamingfrog/utils/aq/` (66 lines)
- wave 0: `uk/co/screamingfrog/utils/ar/` (89 lines)
- wave 0: `uk/co/screamingfrog/utils/au/` (8 lines)
- wave 0: `uk/co/screamingfrog/utils/av/` (105 lines)
- wave 0: `uk/co/screamingfrog/utils/ax/` (268 lines)
- wave 0: `uk/co/screamingfrog/utils/az/` (665 lines)
- wave 0: `uk/co/screamingfrog/utils/b/` (2440 lines)
- wave 0: `uk/co/screamingfrog/utils/ba/` (348 lines)
- wave 0: `uk/co/screamingfrog/utils/be/a/` (64 lines)
- wave 0: `uk/co/screamingfrog/utils/be/a/a/` (390 lines)
- wave 0: `uk/co/screamingfrog/utils/bf/` (120 lines)
- wave 0: `uk/co/screamingfrog/utils/bg/f/b/` (214 lines)
- wave 0: `uk/co/screamingfrog/utils/bg/f/c/` (88 lines)
- wave 0: `uk/co/screamingfrog/utils/bg/h/` (298 lines)
- wave 0: `uk/co/screamingfrog/utils/bg/o/` (323 lines)
- wave 0: `uk/co/screamingfrog/utils/bh/` (1125 lines)
- wave 0: `uk/co/screamingfrog/utils/c/` (36 lines)
- wave 0: `uk/co/screamingfrog/utils/co2/` (50 lines)
- wave 0: `uk/co/screamingfrog/utils/f/` (259 lines)
- wave 0: `uk/co/screamingfrog/utils/h/` (145 lines)
- wave 0: `uk/co/screamingfrog/utils/k/` (87 lines)
- wave 0: `uk/co/screamingfrog/utils/l/` (934 lines)
- wave 0: `uk/co/screamingfrog/utils/o/` (33 lines)
- wave 0: `uk/co/screamingfrog/utils/q/` (6 lines)
- wave 0: `uk/co/screamingfrog/utils/s/` (20 lines)
- wave 0: `uk/co/screamingfrog/utils/t/` (39 lines)
- wave 0: `uk/co/screamingfrog/utils/u/` (68 lines)
- wave 0: `uk/co/screamingfrog/utils/updatechecker/`, `uk/co/screamingfrog/utils/utils/`, tangled: one piece (3241 lines)
- wave 0: `uk/co/screamingfrog/utils/w/` (497 lines)
- wave 0: `uk/co/screamingfrog/utils/y/` (20 lines)
- wave 1: `seo/spider/util/a/` (122 lines)
- wave 1: `uk/co/screamingfrog/db/utils/b/` (1475 lines)
- wave 1: `uk/co/screamingfrog/seospider/ae/` (30 lines)
- wave 1: `uk/co/screamingfrog/seospider/ah/` (297 lines)
- wave 1: `uk/co/screamingfrog/seospider/api/c/b/a/` (49 lines)
- wave 1: `uk/co/screamingfrog/seospider/api/pagespeed/json/a/a/` (2446 lines)
- wave 1: `uk/co/screamingfrog/seospider/aq/a/` (551 lines)
- wave 1: `uk/co/screamingfrog/seospider/az/` (170 lines)
- wave 1: `uk/co/screamingfrog/seospider/data/link/` (20 lines)
- wave 1: `uk/co/screamingfrog/seospider/structured/data/e/` (77 lines)
- wave 1: `uk/co/screamingfrog/seospider/structured/data/e/c/` (561 lines)
- wave 1: `uk/co/screamingfrog/seospider/u/a/c/` (456 lines)
- wave 1: `uk/co/screamingfrog/seospider/u/a/d/` (255 lines)
- wave 1: `uk/co/screamingfrog/seospider/u/b/a/` (26 lines)
- wave 1: `uk/co/screamingfrog/util/a/a/` (86 lines)
- wave 1: `uk/co/screamingfrog/utils/a/a/` (375 lines)
- wave 1: `uk/co/screamingfrog/utils/ag/` (146 lines)
- wave 1: `uk/co/screamingfrog/utils/am/` (209 lines)
- wave 1: `uk/co/screamingfrog/utils/archive/` (470 lines)
- wave 1: `uk/co/screamingfrog/utils/aw/` (507 lines)
- wave 1: `uk/co/screamingfrog/utils/bc/` (437 lines)
- wave 1: `uk/co/screamingfrog/utils/bg/` (402 lines)
- wave 1: `uk/co/screamingfrog/utils/bg/b/a/` (166 lines)
- wave 1: `uk/co/screamingfrog/utils/bg/f/h/` (593 lines)
- wave 1: `uk/co/screamingfrog/utils/bg/f/l/` (105 lines)
- wave 1: `uk/co/screamingfrog/utils/bg/i/` (34 lines)
- wave 1: `uk/co/screamingfrog/utils/bg/j/b/` (673 lines)
- wave 1: `uk/co/screamingfrog/utils/bg/m/a/a/` (67 lines)
- wave 1: `uk/co/screamingfrog/utils/bg/m/b/` (586 lines)
- wave 1: `uk/co/screamingfrog/utils/bi/` (372 lines)
- wave 1: `uk/co/screamingfrog/utils/bl/` (113 lines)
- wave 1: `uk/co/screamingfrog/utils/d/a/` (821 lines)
- wave 1: `uk/co/screamingfrog/utils/g/a/` (188 lines)
- wave 1: `uk/co/screamingfrog/utils/jna/` (84 lines)
- wave 1: `uk/co/screamingfrog/utils/updatechecker/a/` (191 lines)
- wave 2: `seo/spider/time/` (79 lines)
- wave 2: `uk/co/screamingfrog/seospider/api/ahrefs/models/` (327 lines)
- wave 2: `uk/co/screamingfrog/seospider/api/c/b/` (110 lines)
- wave 2: `uk/co/screamingfrog/seospider/api/ga4/dimension_filter/` (105 lines)
- wave 2: `uk/co/screamingfrog/seospider/api/ga4/f/` (40 lines)
- wave 2: `uk/co/screamingfrog/seospider/api/pagespeed/json/deserializers/` (28 lines)
- wave 2: `uk/co/screamingfrog/seospider/aq/` (147 lines)
- wave 2: `uk/co/screamingfrog/seospider/data/b/` (135 lines)
- wave 2: `uk/co/screamingfrog/seospider/linkpath/` (266 lines)
- wave 2: `uk/co/screamingfrog/utils/ab/` (96 lines)
- wave 2: `uk/co/screamingfrog/utils/bg/f/` (329 lines)
- wave 2: `uk/co/screamingfrog/utils/bg/f/b/a/` (57 lines)
- wave 2: `uk/co/screamingfrog/utils/bg/n/` (257 lines)
- wave 2: `uk/co/screamingfrog/utils/bk/` (256 lines)
- wave 2: `uk/co/screamingfrog/utils/colours/` (56 lines)
- wave 2: `uk/co/screamingfrog/utils/r/` (77 lines)
- wave 3: `uk/co/screamingfrog/db/utils/` (1166 lines)
- wave 3: `uk/co/screamingfrog/seospider/api/ahrefs/models/limitsandusage/` (242 lines)
- wave 3: `uk/co/screamingfrog/utils/ace_editor/` (369 lines)
- wave 3: `uk/co/screamingfrog/utils/ad/` (651 lines)
- wave 3: `uk/co/screamingfrog/utils/api/google/`, `uk/co/screamingfrog/utils/v/a/`, tangled: one piece (1452 lines)
- wave 3: `uk/co/screamingfrog/utils/bg/f/a/` (76 lines)
- wave 3: `uk/co/screamingfrog/utils/bg/f/g/` (103 lines)
- wave 3: `uk/co/screamingfrog/utils/bg/f/j/` (22 lines)
- wave 3: `uk/co/screamingfrog/utils/m/a/` (31 lines)
- wave 4: `uk/co/screamingfrog/db/utils/a/` (143 lines)
- wave 4: `uk/co/screamingfrog/seospider/api/ga4/a/` (97 lines)
- wave 4: `uk/co/screamingfrog/seospider/structured/data/e/a/` (1978 lines)
- wave 4: `uk/co/screamingfrog/utils/ae/` (424 lines)
- wave 4: `uk/co/screamingfrog/utils/aj/` (644 lines)
- wave 4: `uk/co/screamingfrog/utils/as/` (20 lines)
- wave 4: `uk/co/screamingfrog/utils/at/` (282 lines)
- wave 4: `uk/co/screamingfrog/utils/bg/j/` (61 lines)
- wave 4: `uk/co/screamingfrog/utils/bg/m/a/b/` (212 lines)
- wave 4: `uk/co/screamingfrog/utils/e/` (219 lines)
- wave 4: `uk/co/screamingfrog/utils/x/` (618 lines)
- wave 5: `uk/co/screamingfrog/seospider/structured/data/e/b/` (814 lines)
- wave 5: `uk/co/screamingfrog/utils/a/` (459 lines)
- wave 5: `uk/co/screamingfrog/utils/aj/a/a/` (198 lines)
- wave 5: `uk/co/screamingfrog/utils/bootstrap/`, `uk/co/screamingfrog/utils/i/`, tangled: one piece (1396 lines)
- wave 6: `seo/spider/columndata/`, `seo/spider/config/`, `seo/spider/config/ai/`, `seo/spider/config/ai/anthropic/`, `seo/spider/config/ai/gemini/`, `seo/spider/config/ai/ollama/`, `seo/spider/config/ai/openai/`, `seo/spider/config/custom/javascript/`, `seo/spider/config/custom/search/`, `seo/spider/config/google/`, `seo/spider/config/json/`, `seo/spider/config/json/schema_validators/`, `seo/spider/configwindows/google/service/`, `seo/spider/e/`, `seo/spider/extraction/`, `seo/spider/google/b/`, `seo/spider/google/searchconsole/`, `seo/spider/googleanalytics/`, `seo/spider/googleanalytics/metricitems/`, `seo/spider/io/`, `seo/spider/net/`, `seo/spider/results/`, `seo/spider/seoelements/`, `seo/spider/sitemap/`, `seo/spider/spider/`, `seo/spider/ui/`, `seo/spider/ui/menu/`, `seo/spider/util/`, `uk/co/screamingfrog/seospider/ae/a/`, `uk/co/screamingfrog/seospider/api/`, `uk/co/screamingfrog/seospider/api/ahrefs/`, `uk/co/screamingfrog/seospider/api/ahrefs/models/batchanalysis/`, `uk/co/screamingfrog/seospider/api/ai/`, `uk/co/screamingfrog/seospider/api/d/`, `uk/co/screamingfrog/seospider/api/d/a/`, `uk/co/screamingfrog/seospider/api/e/`, `uk/co/screamingfrog/seospider/api/ga4/`, `uk/co/screamingfrog/seospider/api/ga4/headers/`, `uk/co/screamingfrog/seospider/api/ga4/metric_items/`, `uk/co/screamingfrog/seospider/api/inspection/json/`, `uk/co/screamingfrog/seospider/api/majestic/`, `uk/co/screamingfrog/seospider/api/pagespeed/`, `uk/co/screamingfrog/seospider/ar/`, `uk/co/screamingfrog/seospider/as/a/`, `uk/co/screamingfrog/seospider/ba/`, `uk/co/screamingfrog/seospider/data/`, `uk/co/screamingfrog/seospider/n/b/`, `uk/co/screamingfrog/seospider/o/`, `uk/co/screamingfrog/seospider/q/a/`, `uk/co/screamingfrog/seospider/scheduler/`, `uk/co/screamingfrog/seospider/storage/`, `uk/co/screamingfrog/seospider/storage/db/`, `uk/co/screamingfrog/seospider/structured/data/a/b/`, `uk/co/screamingfrog/seospider/structured/data/d/`, `uk/co/screamingfrog/seospider/structured/data/raw/`, `uk/co/screamingfrog/seospider/ui/b/`, `uk/co/screamingfrog/seospider/ui/crawl_config/c/b/a/`, `uk/co/screamingfrog/seospider/ui/crawl_config/c/b/d/`, `uk/co/screamingfrog/seospider/ui/crawl_config/custom/presets_list/`, `uk/co/screamingfrog/seospider/ui/d/`, `uk/co/screamingfrog/seospider/url_path_limits/`, `uk/co/screamingfrog/ui/crawloverview/b/`, `uk/co/screamingfrog/ui/crawloverview/embeddings/`, `uk/co/screamingfrog/ui/visualisations/`, `uk/co/screamingfrog/ui/visualisations/a/`, `uk/co/screamingfrog/utils/bg/b/`, `uk/co/screamingfrog/utils/bg/m/`, `uk/co/screamingfrog/utils/bj/`, `uk/co/screamingfrog/utils/g/b/`, `uk/co/screamingfrog/utils/presets_list/`, tangled: one piece (135993 lines)
- wave 6: `uk/co/screamingfrog/utils/aj/a/` (157 lines)
- wave 6: `uk/co/screamingfrog/utils/ay/` (83 lines)
- wave 6: `uk/co/screamingfrog/utils/j/` (179 lines)
- wave 6: `uk/co/screamingfrog/utils/p/` (88 lines)
- wave 7: `seo/spider/a/` (277 lines)
- wave 7: `seo/spider/b/` (20 lines)
- wave 7: `seo/spider/config/a/` (169 lines)
- wave 7: `seo/spider/f/` (940 lines)
- wave 7: `seo/spider/google/searchconsole/a/` (217 lines)
- wave 7: `seo/spider/google/searchconsole/b/` (662 lines)
- wave 7: `seo/spider/googleanalytics/a/` (159 lines)
- wave 7: `seo/spider/h/` (621 lines)
- wave 7: `seo/spider/i/` (65 lines)
- wave 7: `seo/spider/spider/a/` (528 lines)
- wave 7: `seo/spider/spider/b/a/` (2830 lines)
- wave 7: `seo/spider/spider/b/a/b/` (334 lines)
- wave 7: `seo/spider/spider/b/a/c/` (160 lines)
- wave 7: `seo/spider/ui/c/` (160 lines)
- wave 7: `seo/spider/ui/e/` (34 lines)
- wave 7: `seo/spider/ui/g/` (1334 lines)
- wave 7: `seo/spider/ui/i/` (468 lines)
- wave 7: `seo/spider/ui/j/` (8801 lines)
- wave 7: `seo/spider/ui/k/` (60 lines)
- wave 7: `seo/spider/ui/m/` (884 lines)
- wave 7: `uk/co/screamingfrog/seospider/ac/` (265 lines)
- wave 7: `uk/co/screamingfrog/seospider/ad/` (1224 lines)
- wave 7: `uk/co/screamingfrog/seospider/ag/` (705 lines)
- wave 7: `uk/co/screamingfrog/seospider/ai/` (190 lines)
- wave 7: `uk/co/screamingfrog/seospider/ak/` (279 lines)
- wave 7: `uk/co/screamingfrog/seospider/al/` (434 lines)
- wave 7: `uk/co/screamingfrog/seospider/an/` (504 lines)
- wave 7: `uk/co/screamingfrog/seospider/ao/` (574 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/a/` (39 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/ahrefs/a/` (129 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/c/` (523 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/c/a/` (79 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/ga4/b/a/` (463 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/ga4/b/b/` (203 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/ga4/c/` (68 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/ga4/e/` (770 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/inspection/` (809 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/inspection/a/` (112 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/pagespeed/a/` (175 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/pagespeed/json/` (166 lines)
- wave 7: `uk/co/screamingfrog/seospider/api/pagespeed/json/a/` (26 lines)
- wave 7: `uk/co/screamingfrog/seospider/at/` (687 lines)
- wave 7: `uk/co/screamingfrog/seospider/au/a/` (714 lines)
- wave 7: `uk/co/screamingfrog/seospider/av/` (880 lines)
- wave 7: `uk/co/screamingfrog/seospider/ax/` (941 lines)
- wave 7: `uk/co/screamingfrog/seospider/c/` (783 lines)
- wave 7: `uk/co/screamingfrog/seospider/d/` (1358 lines)
- wave 7: `uk/co/screamingfrog/seospider/data/a/` (196 lines)
- wave 7: `uk/co/screamingfrog/seospider/data/c/` (95 lines)
- wave 7: `uk/co/screamingfrog/seospider/htmldiff/` (174 lines)
- wave 7: `uk/co/screamingfrog/seospider/i/` (34 lines)
- wave 7: `uk/co/screamingfrog/seospider/k/` (684 lines)
- wave 7: `uk/co/screamingfrog/seospider/l/` (2981 lines)
- wave 7: `uk/co/screamingfrog/seospider/mcp/a/` (4908 lines)
- wave 7: `uk/co/screamingfrog/seospider/mcp/a/a/` (2671 lines)
- wave 7: `uk/co/screamingfrog/seospider/n/c/` (1319 lines)
- wave 7: `uk/co/screamingfrog/seospider/o/a/` (87 lines)
- wave 7: `uk/co/screamingfrog/seospider/p/` (1673 lines)
- wave 7: `uk/co/screamingfrog/seospider/s/` (142 lines)
- wave 7: `uk/co/screamingfrog/seospider/scheduler/a/` (550 lines)
- wave 7: `uk/co/screamingfrog/seospider/scheduler/b/` (468 lines)
- wave 7: `uk/co/screamingfrog/seospider/scheduler/c/` (2088 lines)
- wave 7: `uk/co/screamingfrog/seospider/scheduler/c/a/` (358 lines)
- wave 7: `uk/co/screamingfrog/seospider/scheduler/c/a/c/` (135 lines)
- wave 7: `uk/co/screamingfrog/seospider/scheduler/d/` (531 lines)
- wave 7: `uk/co/screamingfrog/seospider/storage/a/` (948 lines)
- wave 7: `uk/co/screamingfrog/seospider/structured/data/a/` (278 lines)
- wave 7: `uk/co/screamingfrog/seospider/structured/data/c/` (157 lines)
- wave 7: `uk/co/screamingfrog/seospider/u/a/a/` (735 lines)
- wave 7: `uk/co/screamingfrog/seospider/u/a/b/` (234 lines)
- wave 7: `uk/co/screamingfrog/seospider/u/b/` (564 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/a/` (698 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/c/` (220 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/crawl_config/a/` (3483 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/crawl_config/c/` (575 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/crawl_config/c/b/b/` (768 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/` (650 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/visual/b/` (596 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/visual/c/` (608 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/crawl_config/g/` (295 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/crawl_config/h/` (78 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/crawl_config/j/` (307 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/crawl_config/n/` (1929 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/crawl_config/q/a/` (157 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/d/a/` (418 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/e/` (102 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/f/` (193 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/i/` (80 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/j/` (279 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/k/` (159 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/l/` (1286 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/n/` (181 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/o/` (756 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/q/b/` (467 lines)
- wave 7: `uk/co/screamingfrog/seospider/ui/r/` (1496 lines)
- wave 7: `uk/co/screamingfrog/seospider/v/` (170 lines)
- wave 7: `uk/co/screamingfrog/seospider/x/` (13 lines)
- wave 7: `uk/co/screamingfrog/seospider/x/a/` (1246 lines)
- wave 7: `uk/co/screamingfrog/ui/a/` (3178 lines)
- wave 7: `uk/co/screamingfrog/ui/b/a/` (712 lines)
- wave 7: `uk/co/screamingfrog/ui/crawloverview/` (2852 lines)
- wave 7: `uk/co/screamingfrog/ui/crawloverview/d/` (1459 lines)
- wave 7: `uk/co/screamingfrog/ui/visualisations/b/` (290 lines)
- wave 7: `uk/co/screamingfrog/util/` (337 lines)
- wave 7: `uk/co/screamingfrog/utils/ai/` (128 lines)
- wave 7: `uk/co/screamingfrog/utils/ak/` (171 lines)
- wave 7: `uk/co/screamingfrog/utils/ap/a/` (1162 lines)
- wave 7: `uk/co/screamingfrog/utils/bb/` (452 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/a/` (101 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/c/` (157 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/d/` (1417 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/e/` (1539 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/f/d/` (654 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/f/e/` (175 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/f/f/` (366 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/f/i/` (107 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/f/k/` (768 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/k/` (275 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/l/` (69 lines)
- wave 7: `uk/co/screamingfrog/utils/bg/m/a/` (715 lines)
- wave 7: `uk/co/screamingfrog/utils/d/` (912 lines)
- wave 7: `uk/co/screamingfrog/utils/g/` (242 lines)
- wave 7: `uk/co/screamingfrog/utils/g/b/a/` (301 lines)
- wave 7: `uk/co/screamingfrog/utils/g/b/a/a/` (60 lines)
- wave 7: `uk/co/screamingfrog/utils/g/b/b/` (1232 lines)
- wave 7: `uk/co/screamingfrog/utils/n/` (74 lines)
- wave 7: `uk/co/screamingfrog/utils/oauth/` (311 lines)
- wave 8: `seo/spider/google/a/` (63 lines)
- wave 8: `seo/spider/spider/b/a/a/` (554 lines)
- wave 8: `seo/spider/ui/b/` (122 lines)
- wave 8: `seo/spider/ui/d/` (764 lines)
- wave 8: `seo/spider/ui/dashboard/model/` (1109 lines)
- wave 8: `seo/spider/ui/f/` (616 lines)
- wave 8: `seo/spider/ui/h/` (733 lines)
- wave 8: `seo/spider/ui/l/a/` (775 lines)
- wave 8: `uk/co/screamingfrog/seospider/`, `uk/co/screamingfrog/seospider/e/`, `uk/co/screamingfrog/seospider/mcp/`, tangled: one piece (4438 lines)
- wave 8: `uk/co/screamingfrog/seospider/a/a/` (283 lines)
- wave 8: `uk/co/screamingfrog/seospider/am/` (520 lines)
- wave 8: `uk/co/screamingfrog/seospider/ap/` (693 lines)
- wave 8: `uk/co/screamingfrog/seospider/api/anthropic/` (619 lines)
- wave 8: `uk/co/screamingfrog/seospider/api/b/` (285 lines)
- wave 8: `uk/co/screamingfrog/seospider/api/gemini/` (878 lines)
- wave 8: `uk/co/screamingfrog/seospider/api/ollama/` (511 lines)
- wave 8: `uk/co/screamingfrog/seospider/api/openai/` (843 lines)
- wave 8: `uk/co/screamingfrog/seospider/au/` (1227 lines)
- wave 8: `uk/co/screamingfrog/seospider/aw/a/` (890 lines)
- wave 8: `uk/co/screamingfrog/seospider/aw/b/` (377 lines)
- wave 8: `uk/co/screamingfrog/seospider/ay/` (444 lines)
- wave 8: `uk/co/screamingfrog/seospider/b/` (452 lines)
- wave 8: `uk/co/screamingfrog/seospider/b/a/` (42 lines)
- wave 8: `uk/co/screamingfrog/seospider/data/d/` (103 lines)
- wave 8: `uk/co/screamingfrog/seospider/h/` (119 lines)
- wave 8: `uk/co/screamingfrog/seospider/j/` (143 lines)
- wave 8: `uk/co/screamingfrog/seospider/languagetool/` (1111 lines)
- wave 8: `uk/co/screamingfrog/seospider/n/` (575 lines)
- wave 8: `uk/co/screamingfrog/seospider/n/a/` (150 lines)
- wave 8: `uk/co/screamingfrog/seospider/n/d/` (425 lines)
- wave 8: `uk/co/screamingfrog/seospider/network/` (98 lines)
- wave 8: `uk/co/screamingfrog/seospider/q/` (300 lines)
- wave 8: `uk/co/screamingfrog/seospider/scheduler/c/a/a/` (65 lines)
- wave 8: `uk/co/screamingfrog/seospider/scheduler/c/a/b/` (42 lines)
- wave 8: `uk/co/screamingfrog/seospider/scheduler/c/a/d/` (65 lines)
- wave 8: `uk/co/screamingfrog/seospider/scheduler/c/a/e/` (64 lines)
- wave 8: `uk/co/screamingfrog/seospider/scheduler/c/a/f/` (63 lines)
- wave 8: `uk/co/screamingfrog/seospider/structured/data/a/a/` (79 lines)
- wave 8: `uk/co/screamingfrog/seospider/t/` (842 lines)
- wave 8: `uk/co/screamingfrog/seospider/u/` (147 lines)
- wave 8: `uk/co/screamingfrog/seospider/u/a/` (271 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/crawl_config/` (645 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/crawl_config/c/a/` (426 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/crawl_config/c/b/c/` (302 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/crawl_config/custom/b/` (1239 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/visual/helpers/` (171 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/crawl_config/d/` (690 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/crawl_config/k/` (610 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/crawl_config/l/` (627 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/crawl_config/o/` (543 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/g/` (486 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/m/` (102 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/p/` (1757 lines)
- wave 8: `uk/co/screamingfrog/seospider/ui/q/c/` (1078 lines)
- wave 8: `uk/co/screamingfrog/seospider/w/` (1522 lines)
- wave 8: `uk/co/screamingfrog/seospider/x/c/` (330 lines)
- wave 8: `uk/co/screamingfrog/ui/` (171 lines)
- wave 8: `uk/co/screamingfrog/ui/crawloverview/a/` (1707 lines)
- wave 8: `uk/co/screamingfrog/ui/crawloverview/c/` (636 lines)
- wave 8: `uk/co/screamingfrog/ui/crawloverview/e/` (1812 lines)
- wave 8: `uk/co/screamingfrog/utils/be/` (98 lines)
- wave 8: `uk/co/screamingfrog/utils/bg/g/` (67 lines)
- wave 8: `uk/co/screamingfrog/utils/bg/j/a/` (42 lines)
- wave 8: `uk/co/screamingfrog/utils/z/` (175 lines)
- wave 9: `seo/spider/c/` (255 lines)
- wave 9: `seo/spider/spider/b/` (721 lines)
- wave 9: `seo/spider/ui/a/` (433 lines)
- wave 9: `seo/spider/ui/dashboard/` (2781 lines)
- wave 9: `seo/spider/ui/dashboard/a/` (805 lines)
- wave 9: `seo/spider/ui/dashboard/persist/` (465 lines)
- wave 9: `uk/co/screamingfrog/seospider/af/` (126 lines)
- wave 9: `uk/co/screamingfrog/seospider/aj/` (651 lines)
- wave 9: `uk/co/screamingfrog/seospider/as/` (412 lines)
- wave 9: `uk/co/screamingfrog/seospider/e/b/` (636 lines)
- wave 9: `uk/co/screamingfrog/seospider/e/c/` (903 lines)
- wave 9: `uk/co/screamingfrog/seospider/e/d/` (853 lines)
- wave 9: `uk/co/screamingfrog/seospider/f/a/` (649 lines)
- wave 9: `uk/co/screamingfrog/seospider/g/` (244 lines)
- wave 9: `uk/co/screamingfrog/seospider/j/a/` (593 lines)
- wave 9: `uk/co/screamingfrog/seospider/m/` (318 lines)
- wave 9: `uk/co/screamingfrog/seospider/scheduler/history/` (394 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/b/` (65 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/c/c/` (241 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/c/d/` (182 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/c/e/` (234 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/custom/` (35 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/custom/a/` (283 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/custom/c/` (266 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/custom/d/` (591 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/visual/a/` (486 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/e/` (122 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/f/` (180 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/g/a/` (324 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/i/` (446 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/l/a/` (909 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/m/` (85 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/crawl_config/p/` (221 lines)
- wave 9: `uk/co/screamingfrog/seospider/ui/q/a/` (6 lines)
- wave 9: `uk/co/screamingfrog/seospider/z/` (316 lines)
- wave 9: `uk/co/screamingfrog/ui/crawloverview/d/a/` (685 lines)
- wave 9: `uk/co/screamingfrog/ui/crawloverview/f/` (382 lines)
- wave 9: `uk/co/screamingfrog/utils/bd/` (105 lines)
- wave 10: `uk/co/screamingfrog/seospider/aw/c/` (229 lines)
- wave 10: `uk/co/screamingfrog/seospider/e/a/` (110 lines)
- wave 10: `uk/co/screamingfrog/seospider/exports/` (1265 lines)
- wave 10: `uk/co/screamingfrog/seospider/f/b/` (8 lines)
- wave 10: `uk/co/screamingfrog/seospider/ui/` (389 lines)
- wave 10: `uk/co/screamingfrog/seospider/ui/crawl_config/custom/extraction/visual/` (48 lines)
- wave 10: `uk/co/screamingfrog/seospider/ui/q/` (434 lines)
- wave 11: `uk/co/screamingfrog/seospider/ui/h/` (961 lines)

### Decisions for the user

**D1** (shape): The app is a server, entered through uk/co/screamingfrog/seospider/SeoSpider.java, uk/co/screamingfrog/util/b/id1595569444.java, uk/co/screamingfrog/utils/be/a/a/id704034140.java. Port every entry point, in that shape?

> Yes: an axum front door (`app front-door`) takes the server over first

**D2** (blocked uk/co/screamingfrog/seospider/): uk/co/screamingfrog/seospider/ is blocked: `org.springframework` has no Rust equivalent. Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D3** (blocked uk/co/screamingfrog/seospider/mcp/): uk/co/screamingfrog/seospider/mcp/ is blocked: `org.springframework` has no Rust equivalent. Rework that part in Rust, or keep the unit outside?

> Research the blocker first; then port it with the piece that uses it

**D4** (dependency org.springframework): No crate does what org.springframework does (used by 2 units; a framework is an application rewrite, not a port). Reimplement what the app uses, or drop the feature?

> Reimplement only the part the app uses, proved by its recorded cases

**D5** (dependency javafx.scene): Which crate replaces javafx.scene (used by 150 units)?

> Research it against primary sources into rust/research/javafx.scene.md before porting what uses it

**D6** (dependency javafx.beans): Which crate replaces javafx.beans (used by 114 units)?

> Research it against primary sources into rust/research/javafx.beans.md before porting what uses it

**D7** (dependency javafx.geometry): Which crate replaces javafx.geometry (used by 85 units)?

> Research it against primary sources into rust/research/javafx.geometry.md before porting what uses it

**D8** (dependency javafx.collections): Which crate replaces javafx.collections (used by 84 units)?

> Research it against primary sources into rust/research/javafx.collections.md before porting what uses it

**D9** (dependency javafx.stage): Which crate replaces javafx.stage (used by 81 units)?

> Research it against primary sources into rust/research/javafx.stage.md before porting what uses it

**D10** (dependency org.controlsfx): Which crate replaces org.controlsfx (used by 81 units)?

> Research it against primary sources into rust/research/org.controlsfx.md before porting what uses it

**D11** (dependency javafx.application): Which crate replaces javafx.application (used by 74 units)?

> Research it against primary sources into rust/research/javafx.application.md before porting what uses it

**D12** (dependency org.apache): Which crate replaces org.apache (used by 33 units)?

> Research it against primary sources into rust/research/org.apache.md before porting what uses it

**D13** (dependency javafx.util): Which crate replaces javafx.util (used by 32 units)?

> Research it against primary sources into rust/research/javafx.util.md before porting what uses it

**D14** (dependency javafx.event): Which crate replaces javafx.event (used by 28 units)?

> Research it against primary sources into rust/research/javafx.event.md before porting what uses it

**D15** (dependency org.jsoup): Which crate replaces org.jsoup (used by 18 units)?

> Research it against primary sources into rust/research/org.jsoup.md before porting what uses it

**D16** (dependency javafx.concurrent): Which crate replaces javafx.concurrent (used by 16 units)?

> Research it against primary sources into rust/research/javafx.concurrent.md before porting what uses it

**D17** (dependency com.google): Which crate replaces com.google (used by 15 units)?

> Research it against primary sources into rust/research/com.google.md before porting what uses it

**D18** (dependency javafx.animation): Which crate replaces javafx.animation (used by 15 units)?

> Research it against primary sources into rust/research/javafx.animation.md before porting what uses it

**D19** (dependency com.hubspot): Which crate replaces com.hubspot (used by 13 units)?

> Research it against primary sources into rust/research/com.hubspot.md before porting what uses it

**D20** (dependency org.w3c): Which crate replaces org.w3c (used by 12 units)?

> Research it against primary sources into rust/research/org.w3c.md before porting what uses it

**D21** (dependency jakarta.validation): Which crate replaces jakarta.validation (used by 9 units)?

> Research it against primary sources into rust/research/jakarta.validation.md before porting what uses it

**D22** (dependency javafx.css): Which crate replaces javafx.css (used by 9 units)?

> Research it against primary sources into rust/research/javafx.css.md before porting what uses it

**D23** (dependency com.nimbusds): Which crate replaces com.nimbusds (used by 6 units)?

> Research it against primary sources into rust/research/com.nimbusds.md before porting what uses it

**D24** (dependency javafx.netscape): Which crate replaces javafx.netscape (used by 5 units)?

> Research it against primary sources into rust/research/javafx.netscape.md before porting what uses it

**D25** (dependency org.antlr): Which crate replaces org.antlr (used by 5 units)?

> Research it against primary sources into rust/research/org.antlr.md before porting what uses it

**D26** (dependency uk.co): Which crate replaces uk.co (used by 5 units)?

> Research it against primary sources into rust/research/uk.co.md before porting what uses it

**D27** (dependency com.github): Which crate replaces com.github (used by 3 units)?

> Research it against primary sources into rust/research/com.github.md before porting what uses it

**D28** (dependency com.microsoft): Which crate replaces com.microsoft (used by 3 units)?

> Research it against primary sources into rust/research/com.microsoft.md before porting what uses it

**D29** (dependency net.sf): Which crate replaces net.sf (used by 3 units)?

> Research it against primary sources into rust/research/net.sf.md before porting what uses it

**D30** (dependency org.jetbrains): Which crate replaces org.jetbrains (used by 3 units)?

> Research it against primary sources into rust/research/org.jetbrains.md before porting what uses it

**D31** (dependency au.com): Which crate replaces au.com (used by 2 units)?

> Research it against primary sources into rust/research/au.com.md before porting what uses it

**D32** (dependency com.helger): Which crate replaces com.helger (used by 2 units)?

> Research it against primary sources into rust/research/com.helger.md before porting what uses it

**D33** (dependency impl.org): Which crate replaces impl.org (used by 2 units)?

> Research it against primary sources into rust/research/impl.org.md before porting what uses it

**D34** (dependency io.modelcontextprotocol): Which crate replaces io.modelcontextprotocol (used by 2 units)?

> Research it against primary sources into rust/research/io.modelcontextprotocol.md before porting what uses it

**D35** (dependency org.codelibs): Which crate replaces org.codelibs (used by 2 units)?

> Research it against primary sources into rust/research/org.codelibs.md before porting what uses it

**D36** (dependency org.sqlite): Which crate replaces org.sqlite (used by 2 units)?

> Research it against primary sources into rust/research/org.sqlite.md before porting what uses it

**D37** (dependency org.xml): Which crate replaces org.xml (used by 2 units)?

> Research it against primary sources into rust/research/org.xml.md before porting what uses it

**D38** (dependency reactor.core): Which crate replaces reactor.core (used by 2 units)?

> Research it against primary sources into rust/research/reactor.core.md before porting what uses it

**D39** (dependency tools.jackson): Which crate replaces tools.jackson (used by 2 units)?

> Research it against primary sources into rust/research/tools.jackson.md before porting what uses it

**D40** (dependency com.apicatalog): Which crate replaces com.apicatalog (used by 1 unit)?

> Research it against primary sources into rust/research/com.apicatalog.md before porting what uses it

**D41** (dependency de.jangassen): Which crate replaces de.jangassen (used by 1 unit)?

> Research it against primary sources into rust/research/de.jangassen.md before porting what uses it

**D42** (dependency jakarta.json): Which crate replaces jakarta.json (used by 1 unit)?

> Research it against primary sources into rust/research/jakarta.json.md before porting what uses it

**D43** (dependency jakarta.mail): Which crate replaces jakarta.mail (used by 1 unit)?

> Research it against primary sources into rust/research/jakarta.mail.md before porting what uses it

**D44** (dependency jakarta.servlet): Which crate replaces jakarta.servlet (used by 1 unit)?

> Research it against primary sources into rust/research/jakarta.servlet.md before porting what uses it

**D45** (dependency javafx.embed): Which crate replaces javafx.embed (used by 1 unit)?

> Research it against primary sources into rust/research/javafx.embed.md before porting what uses it

**D46** (dependency org.brotli): Which crate replaces org.brotli (used by 1 unit)?

> Research it against primary sources into rust/research/org.brotli.md before porting what uses it

**D47** (dependency org.commonmark): Which crate replaces org.commonmark (used by 1 unit)?

> Research it against primary sources into rust/research/org.commonmark.md before porting what uses it

**D48** (dependency org.json): Which crate replaces org.json (used by 1 unit)?

> Research it against primary sources into rust/research/org.json.md before porting what uses it

**D49** (dependency org.languagetool): Which crate replaces org.languagetool (used by 1 unit)?

> Research it against primary sources into rust/research/org.languagetool.md before porting what uses it

**D50** (dependency org.netpreserve): Which crate replaces org.netpreserve (used by 1 unit)?

> Research it against primary sources into rust/research/org.netpreserve.md before porting what uses it

**D51** (dependency org.nibor): Which crate replaces org.nibor (used by 1 unit)?

> Research it against primary sources into rust/research/org.nibor.md before porting what uses it

**D52** (dependency org.reactfx): Which crate replaces org.reactfx (used by 1 unit)?

> Research it against primary sources into rust/research/org.reactfx.md before porting what uses it

**D53** (dependency org.semarglproject): Which crate replaces org.semarglproject (used by 1 unit)?

> Research it against primary sources into rust/research/org.semarglproject.md before porting what uses it

**D54** (dependency org.topbraid): Which crate replaces org.topbraid (used by 1 unit)?

> Research it against primary sources into rust/research/org.topbraid.md before porting what uses it

**D55** (dependency org.apache.commons): org.apache.commons maps to std, itertools only in part (used by 206 units). Use it?

> Use std, itertools, and record cases for the behavior it does not cover

**D56** (dependency com.google.common): com.google.common maps to std, itertools, indexmap only in part (used by 37 units; Guava spans many crates). Use it?

> Use std, itertools, indexmap, and record cases for the behavior it does not cover

**D57** (dependency com.ibm.icu): com.ibm.icu maps to icu only in part (used by 2 units). Use it?

> Use icu, and record cases for the behavior it does not cover

**D58** (tangled units): uk/co/screamingfrog/utils/updatechecker/, uk/co/screamingfrog/utils/utils/ import each other (3241 lines). Port them as one piece?

> Yes: one piece in wave 0, no glue between its parts

**D59** (tangled units): uk/co/screamingfrog/utils/api/google/, uk/co/screamingfrog/utils/v/a/ import each other (1452 lines). Port them as one piece?

> Yes: one piece in wave 3, no glue between its parts

**D60** (tangled units): uk/co/screamingfrog/utils/bootstrap/, uk/co/screamingfrog/utils/i/ import each other (1396 lines). Port them as one piece?

> Yes: one piece in wave 5, no glue between its parts

**D61** (tangled units): seo/spider/columndata/, seo/spider/config/, seo/spider/config/ai/, seo/spider/config/ai/anthropic/, seo/spider/config/ai/gemini/, seo/spider/config/ai/ollama/, seo/spider/config/ai/openai/, seo/spider/config/custom/javascript/, seo/spider/config/custom/search/, seo/spider/config/google/, seo/spider/config/json/, seo/spider/config/json/schema_validators/, seo/spider/configwindows/google/service/, seo/spider/e/, seo/spider/extraction/, seo/spider/google/b/, seo/spider/google/searchconsole/, seo/spider/googleanalytics/, seo/spider/googleanalytics/metricitems/, seo/spider/io/, seo/spider/net/, seo/spider/results/, seo/spider/seoelements/, seo/spider/sitemap/, seo/spider/spider/, seo/spider/ui/, seo/spider/ui/menu/, seo/spider/util/, uk/co/screamingfrog/seospider/ae/a/, uk/co/screamingfrog/seospider/api/, uk/co/screamingfrog/seospider/api/ahrefs/, uk/co/screamingfrog/seospider/api/ahrefs/models/batchanalysis/, uk/co/screamingfrog/seospider/api/ai/, uk/co/screamingfrog/seospider/api/d/, uk/co/screamingfrog/seospider/api/d/a/, uk/co/screamingfrog/seospider/api/e/, uk/co/screamingfrog/seospider/api/ga4/, uk/co/screamingfrog/seospider/api/ga4/headers/, uk/co/screamingfrog/seospider/api/ga4/metric_items/, uk/co/screamingfrog/seospider/api/inspection/json/, uk/co/screamingfrog/seospider/api/majestic/, uk/co/screamingfrog/seospider/api/pagespeed/, uk/co/screamingfrog/seospider/ar/, uk/co/screamingfrog/seospider/as/a/, uk/co/screamingfrog/seospider/ba/, uk/co/screamingfrog/seospider/data/, uk/co/screamingfrog/seospider/n/b/, uk/co/screamingfrog/seospider/o/, uk/co/screamingfrog/seospider/q/a/, uk/co/screamingfrog/seospider/scheduler/, uk/co/screamingfrog/seospider/storage/, uk/co/screamingfrog/seospider/storage/db/, uk/co/screamingfrog/seospider/structured/data/a/b/, uk/co/screamingfrog/seospider/structured/data/d/, uk/co/screamingfrog/seospider/structured/data/raw/, uk/co/screamingfrog/seospider/ui/b/, uk/co/screamingfrog/seospider/ui/crawl_config/c/b/a/, uk/co/screamingfrog/seospider/ui/crawl_config/c/b/d/, uk/co/screamingfrog/seospider/ui/crawl_config/custom/presets_list/, uk/co/screamingfrog/seospider/ui/d/, uk/co/screamingfrog/seospider/url_path_limits/, uk/co/screamingfrog/ui/crawloverview/b/, uk/co/screamingfrog/ui/crawloverview/embeddings/, uk/co/screamingfrog/ui/visualisations/, uk/co/screamingfrog/ui/visualisations/a/, uk/co/screamingfrog/utils/bg/b/, uk/co/screamingfrog/utils/bg/m/, uk/co/screamingfrog/utils/bj/, uk/co/screamingfrog/utils/g/b/, uk/co/screamingfrog/utils/presets_list/ import each other (135993 lines). Port them as one piece?

> Yes: one piece in wave 6, no glue between its parts

**D62** (tangled units): uk/co/screamingfrog/seospider/, uk/co/screamingfrog/seospider/e/, uk/co/screamingfrog/seospider/mcp/ import each other (4438 lines). Port them as one piece?

> Yes: one piece in wave 8, no glue between its parts

