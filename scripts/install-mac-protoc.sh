#!/usr/bin/env bash
# Use the Intel compiler directly so Homebrew need not build protobuf from source.
set -euo pipefail

dest="$(mktemp -d "$RUNNER_TEMP/protoc.XXXXXX")"
cd "$dest"
curl --fail --location --retry 3 --output protoc.zip \
  https://github.com/protocolbuffers/protobuf/releases/download/v33.2/protoc-33.2-osx-x86_64.zip
echo 'dba51cfcc85076d56e7de01a647865c5a7f995c3dce427d5215b53e50b7be43f  protoc.zip' | shasum -a 256 -c -
unzip -q protoc.zip
bin/protoc --version
echo "$dest/bin" >> "$GITHUB_PATH"
