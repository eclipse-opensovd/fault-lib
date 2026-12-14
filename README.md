<!--
SPDX-License-Identifier: Apache-2.0
SPDX-FileCopyrightText: 2026 The Contributors to Eclipse OpenSOVD (see CONTRIBUTORS)

See the NOTICE file(s) distributed with this work for additional
information regarding copyright ownership.

This program and the accompanying materials are made available under the
terms of the Apache License Version 2.0 which is available at
https://www.apache.org/licenses/LICENSE-2.0
-->

# Diagnostic Fault Library

A Rust library for managing diagnostic fault reporting, processing, and querying
in Software-Defined Vehicles.  The library implements the **fault lifecycle**
defined by ISO 14229 (UDS) and exposes fault state through an
[OpenSOVD](https://covesa.github.io/OpenSOVD/)-compatible interface.

---

## 📂 Project Structure

```text
fault-lib/
├── src/
│   ├── common/          # Shared types: FaultId, FaultRecord, FaultCatalog, debounce …
│   ├── fault_lib/       # Reporter-side API (fault reporting, enabling conditions)
│   ├── dfm_lib/         # Diagnostic Fault Manager (processing, SOVD, KVS storage)
│   └── xtask/           # Developer automation (cargo xtask …)
├── tests/
│   └── integration/     # Integration tests (fault-lib ↔ DFM end-to-end)
├── examples/            # Runnable examples (DFM, SOVD fault manager, tst_app)
├── docs/                # Sphinx documentation
│   └── design/          # Architecture & design decisions
├── .github/workflows/   # CI/CD pipelines
├── .vscode/             # Recommended VS Code settings
├── bazel/               # Bazel macros and consumer test
├── BUILD.bazel          # Root Bazel targets
├── MODULE.bazel         # Bazel module dependencies (bzlmod)
├── Cargo.toml           # Rust workspace root
├── LICENSE              # Apache-2.0
└── README.md            # This file
```

### Source Crates

| Crate | Description |
|-------|-------------|
| `common` | Foundational types shared by reporters and DFM: `FaultId`, `FaultRecord`, `FaultCatalog`, `DebounceMode`, compliance tags, IPC timestamps. |
| `fault_lib` | **Reporter-side API.** Applications use `Reporter` to publish fault records to DFM via iceoryx2 IPC. Includes enabling-condition guards and builder-pattern catalog configuration. |
| `dfm_lib` | **Diagnostic Fault Manager.** Receives records via `FaultRecordProcessor`, manages lifecycle state, persists to KVS (`KvsSovdFaultStateStorage`), and exposes faults through `SovdFaultManager`. |
| `xtask` | Developer automation tasks (e.g., code generation helpers). |

---

## 🚀 Getting Started

### 1️⃣ Clone the Repository

```sh
git clone https://github.com/eclipse-opensovd/fault-lib.git
cd fault-lib
```

### 2️⃣ Build

```sh
# Cargo (all crates)
cargo build --workspace

# Bazel (all targets)
bazel build //src/...
```

### 3️⃣ Run Examples

Start the Diagnostic Fault Manager (DFM):

```sh
cargo run -p dfm_lib --example dfm
```

The `dfm` process uses hardcoded fault catalogs matching the JSON files in
`src/fault_lib/tests/data/`.  When ready you will see:

```text
[INFO  dfm_lib::fault_lib_communicator] FaultLibCommunicator listening...
```

In a **separate terminal**, start a reporter application:

```sh
cargo run -p fault_lib --features testutils --example tst_app -- -c src/fault_lib/tests/data/hvac_fault_catalog.json
# or
cargo run -p fault_lib --features testutils --example tst_app -- -c src/fault_lib/tests/data/ivi_fault_catalog.json
```

The `tst_app` reporter loops 20 times over every fault in the catalog,
alternating between `Failed` and `Passed` with a 200 ms delay.

For C/C++ applications, see the [reporter C ABI and C++17 binding](src/fault_ffi/README.md)
and the [runnable C++17 example](examples/cpp_reporter/README.md).

### 4️⃣ Run Tests

```sh
# All workspace tests (unit + integration)
cargo test --workspace

# Integration tests only
cargo test -p integration_tests

# Bazel tests
bazel test //...
```

#### Integration Tests

The `tests/integration/` crate contains a comprehensive end-to-end test suite
exercising the full fault-lib - DFM - SOVD pipeline **without IPC**:

| Module | What it covers |
|--------|----------------|
| `test_report_and_query` | Basic report - process - SOVD query flow |
| `test_lifecycle_transitions` | Full lifecycle: NotTested - PreFailed - Failed - Passed |
| `test_persistent_storage` | KVS persistence across DFM restart, delete operations |
| `test_multi_catalog` | Multi-tenant catalog isolation, cross-catalog independence |
| `test_debounce_aging_cycles_ec` | Debounce, aging policies, operation cycles, enabling conditions |
| `test_error_paths` | Error handling, validation, edge cases |
| `test_boundary_values` | Boundary conditions, limits, overflow scenarios |
| `test_concurrent_access` | Thread safety, concurrent publish/query |
| `test_ipc_query` | IPC-based SOVD query/clear protocol |
| `test_json_catalog` | JSON catalog parsing, validation |

---

## Using fault-lib from another Bazel module

`rules_rust` 0.71.1 and later reject a crate universe without a lockfile in a
non-root module, so fault-lib cannot be used with `bazel_dep`. Fetch it as a
source archive instead. Its `MODULE.bazel` is then not evaluated, so the
consuming module declares the crates of fault-lib itself.

Add this to the `MODULE.bazel` of the consuming module:

```starlark
http_archive = use_repo_rule("@bazel_tools//tools/build_defs/repo:http.bzl", "http_archive")

http_archive(
    name = "score_fault_lib",
    integrity = "sha256-...",
    strip_prefix = "fault-lib-<commit>",
    urls = ["https://github.com/eclipse-opensovd/fault-lib/archive/<commit>.tar.gz"],
)

bazel_dep(name = "rules_rust", version = "0.71.3")
single_version_override(
    module_name = "rules_rust",
    version = "0.71.3",
)

rust = use_extension("@rules_rust//rust:extensions.bzl", "rust")
rust.toolchain(
    edition = "2024",
    versions = ["1.91.0"],
)
use_repo(rust, "rust_toolchains")

register_toolchains("@rust_toolchains//:all")

crate_universe = use_extension("@rules_rust//crate_universe:extensions.bzl", "crate")

# Copy the annotations from fault-lib's MODULE.bazel here, with
# "@score_fault_lib//patches:..." instead of "//patches:...".

crate_universe.from_cargo(
    name = "fault_lib_crates",
    cargo_lockfile = "@score_fault_lib//:Cargo.lock",
    manifests = ["@score_fault_lib//:Cargo.toml"],
    skip_cargo_lockfile_overwrite = True,
    supported_platform_triples = [
        "aarch64-apple-darwin",
        "aarch64-unknown-linux-gnu",
        "x86_64-unknown-linux-gnu",
    ],
)
use_repo(crate_universe, "fault_lib_crates")
```

The repository names `score_fault_lib` and `fault_lib_crates` are required. Keep
the crate annotations in sync when updating fault-lib.

Then depend on the public targets in the root package:

```starlark
rust_binary(
    name = "my_app",
    srcs = ["main.rs"],
    edition = "2024",
    deps = [
        "@score_fault_lib//:common",
        "@score_fault_lib//:dfm_lib",
        "@score_fault_lib//:fault_lib",
    ],
)
```

The Diagnostic Fault Manager executable is `@score_fault_lib//:dfm`. On macOS,
also copy the `build:macos` options from fault-lib's `.bazelrc`.

C and C++17 consumers can use `@score_fault_lib//src/fault_ffi:c_api` and
`@score_fault_lib//src/fault_ffi:cpp_api`. Add these direct dependencies to the
consumer's `MODULE.bazel` for the reporter's Bazel package:

```starlark
bazel_dep(name = "rules_cc", version = "0.2.8")
bazel_dep(name = "platforms", version = "1.1.0")
```

See the [reporter binding guide](src/fault_ffi/README.md) for linking and testing.

[`bazel/consumer-test`](bazel/consumer-test) is a complete consumer that CI
builds. It uses `local_repository` instead of `http_archive`, to test the
current sources.

---

## 🛠 Quality Gates

CI automatically runs these checks on every PR and push to `main`.
To run them locally before pushing:

### Format check

```sh
cargo fmt --all -- --check
```

### Lint

```sh
cargo clippy --workspace --all-targets -- \
  -D warnings -D clippy::unwrap_used -D clippy::expect_used \
  -D clippy::todo -D clippy::unimplemented -A clippy::new_without_default
```

### Build & test

```sh
cargo build --workspace
cargo test --workspace
bazel build //src/...
bazel test //...
```

### External Bazel consumer

```sh
cd bazel/consumer-test
bazel build //...
```

### Miri (Undefined Behavior)

```sh
cargo +nightly miri test --workspace
```

### Pre-commit hooks

Formatting, linting and license headers are checked by the [pre-commit](https://pre-commit.com/)
hooks. Running them requires [uv](https://docs.astral.sh/uv/).

```sh
# Run all hooks
uv run --group tools prek run --all-files
# Install them as Git hooks
uv run --group tools prek install
```

### Dependency policy

```sh
cargo deny check
```

---

## 📖 Documentation

| Document | Description |
|----------|-------------|
| [Design](docs/design/design.md) | Architecture and design decisions |

To build the documentation locally, see [docs/README.md](docs/README.md).
