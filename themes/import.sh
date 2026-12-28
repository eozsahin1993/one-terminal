#!/bin/sh
# themes/import.sh <a clone of mbadolato/iTerm2-Color-Schemes>
# Writes the colors in themes.txt again, from the schemes that it names. To add a theme, add a line
# with its name and scheme, and its author's license to LICENSES.md, and run this.
set -eu
cd "$(dirname "$0")"
awk -F ' *[|] *' -v schemes="$1/ghostty/" '
  /^#/ || !NF { print; next }
  $2 ~ /^own: / { print; next }
  {
    split("", color)
    while ((got = (getline line < (schemes $2))) > 0) {
      sub(/^palette = /, "", line)
      split(line, part, / *= *#/)
      color[part[1]] = part[2]
    }
    if (got < 0) { print "no scheme " $2 >"/dev/stderr"; exit 1 }
    row = color["background"] " " color["foreground"] " " color["cursor-color"] " " color["selection-background"]
    for (i = 0; i < 16; i++) row = row " " color[i]
    print $1 " | " $2 " | " row
  }' themes.txt >themes.new
mv themes.new themes.txt
