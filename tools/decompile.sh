#!/usr/bin/env bash
# Reproduce the reverse-engineering inputs: unzip the installed SEO Spider jar and
# decompile it, then (optionally) regenerate spec/.
#
#   tools/decompile.sh                 # defaults: /tmp/sfjar and /tmp/jadxout
#   SF_JAR_DIR=~/rea/jar JADX_DIR=~/rea/src tools/decompile.sh --spec
#
# Needs: jadx (brew install jadx), unzip, python3.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
APP="${SF_APP:-/Applications/Screaming Frog SEO Spider.app}"
SF_JAR_DIR="${SF_JAR_DIR:-/tmp/sfjar}"
JADX_DIR="${JADX_DIR:-/tmp/jadxout}"
JAR="$APP/Contents/Java/ScreamingFrogSEOSpider.jar"

[ -f "$JAR" ] || { echo "jar not found: $JAR (set SF_APP)" >&2; exit 1; }
command -v jadx >/dev/null || { echo "jadx not installed (brew install jadx)" >&2; exit 1; }

echo "unzipping $JAR -> $SF_JAR_DIR"
rm -rf "$SF_JAR_DIR" && mkdir -p "$SF_JAR_DIR"
unzip -q "$JAR" -d "$SF_JAR_DIR"

echo "decompiling -> $JADX_DIR"
rm -rf "$JADX_DIR" && mkdir -p "$JADX_DIR"
jadx -d "$JADX_DIR" --no-res "$JAR"

# --help works without a licence file, so it is the behavioural surface we can record.
echo "capturing the licence-free CLI help"
"$APP/Contents/jre/bin/java" -Xmx512m \
  -cp "$SF_JAR_DIR:$APP/Contents/Java/lib/*" \
  -Duser.language=en -Duser.country=US \
  uk.co.screamingfrog.seospider.SeoSpider --help \
  > "$HERE/../docs/original-cli-help.txt" 2>/dev/null || true

if [ "${1:-}" = "--spec" ]; then
  echo "regenerating spec/"
  SF_JAR_DIR="$SF_JAR_DIR" JADX_DIR="$JADX_DIR/sources" python3 "$HERE/extract_spec.py"
fi
