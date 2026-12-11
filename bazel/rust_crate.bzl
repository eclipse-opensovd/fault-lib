# SPDX-License-Identifier: Apache-2.0
# SPDX-FileCopyrightText: 2026 The Contributors to Eclipse OpenSOVD (see CONTRIBUTORS)
#
# See the NOTICE file(s) distributed with this work for additional
# information regarding copyright ownership.
#
# This program and the accompanying materials are made available under the
# terms of the Apache License Version 2.0 which is available at
# https://www.apache.org/licenses/LICENSE-2.0

"""Rust target wrappers for fault-lib workspace crates."""

load("@fault_lib_crates//:defs.bzl", "aliases", _crate_deps = "crate_deps")
load("@rules_rust//rust:defs.bzl", "rust_binary", "rust_library", "rust_test")

def workspace_rust_library(
        crate_deps = [],
        deps = [],
        visibility = ["//:workspace_crates"],
        **kwargs):
    """Defines a Rust 2024 library with explicitly selected Cargo dependencies."""
    rust_library(
        aliases = aliases(),
        edition = "2024",
        deps = deps + _crate_deps(crate_deps),
        visibility = visibility,
        **kwargs
    )

def workspace_rust_binary(
        crate_deps = [],
        deps = [],
        visibility = ["//:workspace_crates"],
        **kwargs):
    """Defines a Rust 2024 binary with explicitly selected Cargo dependencies."""
    rust_binary(
        aliases = aliases(),
        edition = "2024",
        deps = deps + _crate_deps(crate_deps),
        visibility = visibility,
        **kwargs
    )

def workspace_rust_test(
        crate_deps = [],
        deps = [],
        **kwargs):
    """Defines a Rust 2024 test with explicitly selected Cargo dependencies."""
    rust_test(
        aliases = aliases(
            normal_dev = True,
        ),
        edition = "2024",
        deps = deps + _crate_deps(crate_deps),
        **kwargs
    )
