# Reverse-engineering inputs

`../spec` is regenerated from a Screaming Frog SEO Spider 25.2.0 install:

```sh
tools/decompile.sh --spec
```

That unzips the jar into `$SF_JAR_DIR`, decompiles it into `$JADX_DIR/sources`, records
`docs/original-cli-help.txt` (the licence-free surface) and rewrites `../spec` with
`extract_spec.py`. The decompiled tree and the jar are not committed.
