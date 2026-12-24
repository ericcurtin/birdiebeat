#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Installs the Dioxus command line tool, which only the Android package needs.
set -eu
dir="$HOME/.local/bin"
mkdir -p "$dir"
curl -fsSL "https://github.com/DioxusLabs/dioxus/releases/download/v${DX_VERSION}/dx-x86_64-unknown-linux-gnu.tar.gz" | tar -xz -C "$dir"
chmod +x "$dir/dx"
echo "$dir" >> "$GITHUB_PATH"
echo "NDK_HOME=${ANDROID_NDK_LATEST_HOME:-$ANDROID_NDK_HOME}" >> "$GITHUB_ENV"
echo "ANDROID_NDK_HOME=${ANDROID_NDK_LATEST_HOME:-$ANDROID_NDK_HOME}" >> "$GITHUB_ENV"
