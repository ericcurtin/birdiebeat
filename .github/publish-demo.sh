#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Adds the recorded video to the release "demo-videos".
set -eu
gh release view demo-videos >/dev/null 2>&1 ||
    gh release create demo-videos --latest=false --title "Demo videos" --notes "The guided tour on each platform. All rounds are made up." ||
    gh release view demo-videos >/dev/null
gh release upload demo-videos dist/birdiebeat-demo-*.mp4 --clobber
