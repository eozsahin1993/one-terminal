#!/bin/bash
# Gets the programs that the checks need, always the same ones, into a folder of this repo, and
# prints the folder to put on the PATH. Nothing is installed.
#
#   packaging/tools.sh [<name>...]    all, or only these
#
# A new version: its address and its SHA-256, which GitHub shows beside each file of a release.
set -euo pipefail
cd "$(dirname "$0")/.."

tools='
chezmoi  darwin-arm64  685845cb4018e9c99c6ab3aa8d14bef095f2d3eef74daf18bf88001bd69de013 twpayne/chezmoi/releases/download/v2.75.0/chezmoi_2.75.0_darwin_arm64.tar.gz
chezmoi  darwin-x86_64 a18794438c8ab013783aeaab29fe88469829afbb87ac8ce83afd4bd53cfa37f1 twpayne/chezmoi/releases/download/v2.75.0/chezmoi_2.75.0_darwin_amd64.tar.gz
nvim     darwin-arm64  e7370c530d093f0e3091fb49a0251f541bfa2dcadc09f39acc78521e0f011c47 neovim/neovim/releases/download/v0.13.0/nvim-macos-arm64.tar.gz
nvim     darwin-x86_64 3762e9267659514fd361f3bed754be47ac28b416c4fa83098c88ff2a286eee79 neovim/neovim/releases/download/v0.13.0/nvim-macos-x86_64.tar.gz
starship darwin-arm64  96fa6d873e164a4a426bdf4189858c6b8ccf7d29375ca2f5b2e6f8082509c8e5 starship/starship/releases/download/v1.28.1/starship-aarch64-apple-darwin.tar.gz
starship darwin-x86_64 d889ede64e6adfc030c3c096ba876f36ac2f9ccbf65e77a97541720ebb300f7e starship/starship/releases/download/v1.28.1/starship-x86_64-apple-darwin.tar.gz
fzf      darwin-arm64  f43e590fdba241a84b4414fce7d81dba0dce74fd03a4e58ce27f9598940d9483 junegunn/fzf/releases/download/v0.77.0/fzf-0.77.0-darwin_arm64.tar.gz
fzf      darwin-x86_64 92b032c369b1170cb11bb6794b22587c5b5f9526b199d61c03f64738cf393a46 junegunn/fzf/releases/download/v0.77.0/fzf-0.77.0-darwin_amd64.tar.gz
zoxide   darwin-arm64  9839424d03dd917b1042f5a2382d23f8681d190542a3983c81a653265db3b1a8 ajeetdsouza/zoxide/releases/download/v0.11.0/zoxide-0.11.0-aarch64-apple-darwin.tar.gz
zoxide   darwin-x86_64 e14c3f17aa93ff5b4478c96ed46fe364b3723a342c8cb2d9255c94b02f75ed76 ajeetdsouza/zoxide/releases/download/v0.11.0/zoxide-0.11.0-x86_64-apple-darwin.tar.gz
gitleaks darwin-arm64  b40ab0ae55c505963e365f271a8d3846efbc170aa17f2607f13df610a9aeb6a5 gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_darwin_arm64.tar.gz
gitleaks darwin-x86_64 dfe101a4db2255fc85120ac7f3d25e4342c3c20cf749f2c20a18081af1952709 gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_darwin_x64.tar.gz
shellcheck darwin-arm64  c014f7e5f766d68c9ce6f2cd322f8c2b7e531dc7ad7f008b30ec76b6d606a307 koalaman/shellcheck/releases/download/v0.12.0/shellcheck-v0.12.0.darwin.aarch64.tar.gz
shellcheck darwin-x86_64 5d7d970bb3b1f4bbc085bb832931732628969873df9e13678cd0204ab540fc65 koalaman/shellcheck/releases/download/v0.12.0/shellcheck-v0.12.0.darwin.x86_64.tar.gz
shellcheck linux-x86_64  11b3672390576d2dc9d7172d52d51a90f917100b07e0f840a1a96bcc6bc9294e koalaman/shellcheck/releases/download/v0.12.0/shellcheck-v0.12.0.linux.x86_64.tar.gz
gitleaks linux-x86_64  551f6fc83ea457d62a0d98237cbad105af8d557003051f41f3e7ca7b3f2470eb gitleaks/gitleaks/releases/download/v8.30.1/gitleaks_8.30.1_linux_x64.tar.gz
'
here=$(uname -s | tr '[:upper:]' '[:lower:]')-$(uname -m)
wanted=" ${*:-chezmoi nvim starship fzf zoxide shellcheck gitleaks} "
folder=$PWD/target/tools
mkdir -p "$folder/files" "$folder/bin"

for name in $wanted; do
  read -r _ _ sum url <<<"$(grep -E "^$name +$here " <<<"$tools")" || true
  [[ -n $url ]] || { echo "tools: no $name for $here" >&2; exit 1; }
  file=$folder/files/$sum
  # Files that a cache kept are checked too, each time.
  if ! echo "$sum  $file" | shasum -a 256 -c --status 2>/dev/null; then
    curl -fsSL --retry 3 -o "$file.new" "https://github.com/$url"
    echo "$sum  $file.new" | shasum -a 256 -c --status || { echo "tools: $url isn't the file it was" >&2; exit 1; }
    mv "$file.new" "$file"
    rm -rf "${folder:?}/$name"
  fi
  if [[ ! -e $folder/$name/$sum ]]; then
    rm -rf "${folder:?}/$name"
    mkdir "$folder/$name"
    tar -xzf "$file" -C "$folder/$name"
    touch "$folder/$name/$sum"
  fi
  program=$(find "$folder/$name" -type f -name "$name" -perm -u+x | head -1)
  ln -sf "$program" "$folder/bin/$name"
done
echo "$folder/bin"
