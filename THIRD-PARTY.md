# Third-party notices

This project is distributed under MIT OR Apache-2.0. It bundles and links third-party work:

| Component | Version | Licence | Purpose |
|---|---|---|---|
| `axe-core` | 4.14.1 | Mozilla Public License 2.0 | Accessibility rules injected into headless Chrome (`vendor/axe.min.js`, full licence text in `vendor/axe.min.js.LICENSE`) |
| Rust crates | see `Cargo.lock` | permissive (MIT / Apache-2.0 / BSD) | HTTP, HTML parsing, serialisation, CLI, async runtime |

`axe-core` is used unmodified. MPL-2.0 is file-level copyleft: it does not affect the licence
of this project's own source, only `vendor/axe.min.js` itself. If you redistribute this
project, keep `vendor/axe.min.js.LICENSE` alongside it.

## Not affiliated

This is an independent reimplementation. **Screaming Frog SEO Spider** is a trademark of
Screaming Frog Ltd. This project is not produced, endorsed, or supported by them. No code from
their distribution is included; the `spec/*.json` files describe their public feature
vocabulary so that tooling can remain compatible.
