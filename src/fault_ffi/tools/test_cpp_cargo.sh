#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# SPDX-FileCopyrightText: 2026 The Contributors to Eclipse OpenSOVD (see CONTRIBUTORS)

set -euo pipefail
root="$(cd "$(dirname "$0")/../../.." && pwd)"
cd "$root"

cargo build --locked -p fault_ffi
target="$(cargo metadata --locked --format-version 1 --no-deps |
    python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')"
build="$(mktemp -d "$target/debug/fault-ffi-cpp.XXXXXX")"
trap 'rm -f -- "$build/consumer" "$build/cpp_reporter"; rmdir -- "$build"' EXIT

flags=(-std=c++17 -Wall -Wextra -Werror -pedantic -pthread -Isrc/fault_ffi/include)
link=(-L"$target/debug" -Wl,-rpath,"$target/debug" -lfault_ffi)
"${CXX:-c++}" "${flags[@]}" src/fault_ffi/tests/consumer.cpp "${link[@]}" -o "$build/consumer"
"${CXX:-c++}" "${flags[@]}" examples/cpp_reporter/main.cpp "${link[@]}" -o "$build/cpp_reporter"

FAULT_FFI_CPP_CONSUMER="$build/consumer" FAULT_FFI_EXAMPLE="$build/cpp_reporter" \
    cargo test --locked -p fault_ffi --test e2e -- --nocapture
