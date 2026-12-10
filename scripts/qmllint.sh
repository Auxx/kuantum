#!/usr/bin/env bash
# Lints every QML file of the widget. Fails on any qmllint warning, except an
# unqualified call to Plasma's i18n functions (i18n, i18nc, i18np, ...):
# Plasma gives every widget those as context properties, which qmllint can't
# see.
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
qmllint=${QMLLINT:-$(command -v qmllint-qt6 || command -v qmllint || echo /usr/lib64/qt6/bin/qmllint)}

mapfile -t files < <(find "$repo/widget" -name '*.qml' | sort)
report=$("$qmllint" --json - "${files[@]}" || true)
jq -e .files <<<"$report" >/dev/null || { echo "qmllint gave no report" >&2; exit 1; }

failed=0
while IFS=$'\t' read -r file id line column offset length type message; do
    if [[ $id == unqualified ]]; then
        name=$(tail -c +"$((offset + 1))" "$file" | head -c "$length")
        [[ $name =~ ^i18n[a-z]*$ ]] && continue
    fi
    echo "${file#"$repo"/}:$line:$column: $type: $message [$id]"
    failed=1
done < <(jq -r '.files[] | .filename as $f | .warnings[]
    | select(.type != "info")
    | [$f, .id, .line, .column, .charOffset, .length, .type, .message] | @tsv' <<<"$report")

if [[ $failed == 0 ]]; then
    echo "qmllint: ${#files[@]} files, no warnings"
fi
exit "$failed"
