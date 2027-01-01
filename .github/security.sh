#!/bin/bash
# Looks for known flaws in the Rust packages, and for a newer Qt than the one in the downloads.
# Writes what it finds into the file that is given, and fails if there is anything. Needs cargo-audit.
set -uo pipefail
cd "$(dirname "$0")/.."
report=${1:-/dev/stdout}
found=

if ! packages=$(cargo audit --color never --deny warnings 2>&1); then
    found+="## Rust packages

\`cargo update\` may be all it takes. Afterwards, run \`packaging/licences.py\`.

\`\`\`
$packages
\`\`\`

"
fi

# The flaws of Qt are not in any list that programs can read. But they are fixed in its later versions, and a
# x.y.0 is too fresh to count.
ours=$(sed -n 's/^ *QT: *//p' .github/workflows/linux.yml | head -1)
site=https://download.qt.io/official_releases/qt
folders() { curl -fsSL --retry 3 "$1/" | grep -oE "href=\"$2/\"" | tr -d '"/' | cut -d= -f2; }
if ! series=$(folders $site '6\.[0-9]+'); then
    found+="The versions of Qt could not be looked up.

"
else
    later=$(for of in $series; do folders "$site/$of" "${of//./\\.}\\.[0-9]+"; done |
        awk -F. -v ours="$ours" 'BEGIN { split(ours, o) } $2 == o[2] && $3 > o[3] || $2 > o[2] && $3 > 0' | sort -V | tail -1)
    [ -z "$later" ] || found+="## Qt

Qt $later is out, and the downloads have $ours. It is \`QT\` in .github/workflows/linux.yml and windows.yml. What was
fixed: https://wiki.qt.io/List_of_known_vulnerabilities_in_Qt_products

"
fi

[ -n "$found" ] || { echo "No known flaws."; exit 0; }
printf %s "$found" | tee "$report"
exit 1
