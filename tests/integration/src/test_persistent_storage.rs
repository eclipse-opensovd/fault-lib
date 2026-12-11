/*
 * SPDX-License-Identifier: Apache-2.0
 * SPDX-FileCopyrightText: 2026 The Contributors to Eclipse OpenSOVD (see CONTRIBUTORS)
 *
 * See the NOTICE file(s) distributed with this work for additional
 * information regarding copyright ownership.
 *
 * This program and the accompanying materials are made available under the
 * terms of the Apache License Version 2.0 which is available at
 * https://www.apache.org/licenses/LICENSE-2.0
 */
//! Persistent storage tests.
//!
//! Tests using the shared KVS directory must run serially. The clear tests
//! use separate processes and private directories to exercise disk reloads.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{env, fs, path::PathBuf, process::Command};

use common::{fault::*, types::to_static_short_string};
use dfm_lib::sovd_fault_manager::Error;
use serial_test::serial;
use tempfile::TempDir;

use crate::helpers::*;

/// **Scenario**: Fault state persists across DFM restart (storage reload).
///
/// Steps:
/// 1. First DFM instance processes a Failed fault → flush to disk
/// 2. Drop the first instance (simulates DFM shutdown)
/// 3. Create a second DFM instance pointing to the same storage dir
/// 4. Query via SOVD — the fault state should still be present
///
/// This mirrors the real deployment where DFM crashes or ECU reboots,
/// and fault history must survive.
///
/// Because the KVS global pool retains instance 0 for the process lifetime,
/// the second harness transparently picks up the same KVS data that was
/// flushed to disk by the first harness.
#[test]
#[serial]
fn fault_state_survives_dfm_restart() {
    // --- First DFM lifetime ---
    {
        let mut harness = TestHarness::new(vec![hvac_catalog_config()]);
        harness.clean_catalogs(&["hvac"]);
        let path = make_path("hvac");

        let record = make_fault_record(FaultId::Numeric(0x7001), LifecycleStage::Failed);
        harness.processor.process_record(&path, &record);

        // Verify it's stored.
        let faults = harness.manager.get_all_faults("hvac").unwrap();
        let fault = faults.iter().find(|f| f.code == "0x7001").unwrap();
        assert_eq!(
            fault.typed_status.as_ref().unwrap().confirmed_dtc,
            Some(true)
        );

        let storage_path = shared_storage_path();
        assert!(storage_path.join("kvs_0_0.json").is_file());
        assert!(storage_path.join("kvs_0_0.hash").is_file());

        // harness dropped here — DFM shuts down.
    }

    // --- Second DFM lifetime (restart) ---
    {
        let harness = TestHarness::new(vec![hvac_catalog_config()]);

        // Query — the fault state should be recovered from the shared KVS.
        let faults = harness.manager.get_all_faults("hvac").unwrap();
        let fault = faults.iter().find(|f| f.code == "0x7001").unwrap();
        let status = fault.typed_status.as_ref().unwrap();

        assert_eq!(
            status.test_failed,
            Some(true),
            "test_failed should persist across restart"
        );
        assert_eq!(
            status.confirmed_dtc,
            Some(true),
            "confirmed_dtc should persist across restart"
        );
    }
}

#[test]
fn delete_fault_clears_persistent_state() {
    run_clear_scenario("single", &["seed", "clear", "verify"]);
}

#[test]
fn delete_all_faults_clears_persistent_state() {
    run_clear_scenario("all", &["seed", "clear", "verify"]);
}

#[test]
fn delete_fault_reports_snapshot_write_failure() {
    run_clear_scenario("single", &["seed", "write-failure"]);
}

#[test]
fn delete_all_faults_reports_snapshot_write_failure() {
    run_clear_scenario("all", &["seed", "write-failure"]);
}

const BLOWER_CODE: &str = "hvac.blower.speed_sensor_mismatch";
const DISPLAY_CODE: &str = "ivi.display.init_timeout";
const CHILD_COMPLETE: &str = "SOVD clear phase completed";

fn run_clear_scenario(operation: &str, phases: &[&str]) {
    let temp_dir = TempDir::new().unwrap();
    let storage_path = temp_dir.path().join("storage");
    fs::create_dir(&storage_path).unwrap();
    let executable = env::current_exe().unwrap();

    for phase in phases {
        let output = Command::new(&executable)
            .args([
                "--ignored",
                "--exact",
                "test_persistent_storage::clear_scenario_child",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("SOVD_CLEAR_TEST_STORAGE", &storage_path)
            .env("SOVD_CLEAR_TEST_OPERATION", operation)
            .env("SOVD_CLEAR_TEST_PHASE", phase)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && stdout.lines().any(|line| line == CHILD_COMPLETE),
            "{operation} clear: {phase} child exited with {}\nstdout:\n{stdout}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
#[ignore = "spawned by the clear persistence tests"]
fn clear_scenario_child() {
    let Some(storage_path) = env::var_os("SOVD_CLEAR_TEST_STORAGE").map(PathBuf::from) else {
        return;
    };
    let phase = env::var("SOVD_CLEAR_TEST_PHASE").unwrap();
    let mut harness = TestHarness::with_storage_path(
        vec![hvac_catalog_config(), ivi_catalog_config()],
        &storage_path,
    );
    let (single, expected) = match env::var("SOVD_CLEAR_TEST_OPERATION").unwrap().as_str() {
        "single" => (true, [false, true, true]),
        "all" => (false, [false, false, true]),
        operation => panic!("unknown clear operation: {operation}"),
    };
    let clear = |harness: &TestHarness| {
        if single {
            harness.manager.delete_fault("hvac", "0x7001")
        } else {
            harness.manager.delete_all_faults("hvac")
        }
    };

    match phase.as_str() {
        "seed" => {
            for (path, fault_id) in [
                ("hvac", FaultId::Numeric(0x7001)),
                (
                    "hvac",
                    FaultId::Text(to_static_short_string(BLOWER_CODE).unwrap()),
                ),
                (
                    "ivi",
                    FaultId::Text(to_static_short_string(DISPLAY_CODE).unwrap()),
                ),
            ] {
                let record = make_fault_record(fault_id, LifecycleStage::Failed);
                harness.processor.process_record(&make_path(path), &record);
            }
        }
        "clear" => {
            assert_fault_statuses(&harness, [true; 3]);
            clear(&harness).unwrap();
            assert_fault_statuses(&harness, expected);
        }
        "verify" => assert_fault_statuses(&harness, expected),
        "write-failure" => {
            assert_fault_statuses(&harness, [true; 3]);
            // Check the absent entity while a flush could still succeed.
            let result = harness.manager.delete_all_faults("absent");
            assert!(
                matches!(result, Err(Error::Storage(_))),
                "expected a missing entity storage error, got {result:?}"
            );
            // Block snapshot writes even if the tests run with elevated privileges.
            fs::rename(
                &storage_path,
                storage_path.with_file_name("original-storage"),
            )
            .unwrap();
            fs::write(&storage_path, b"not a directory").unwrap();
            assert_eq!(
                harness.manager.delete_fault("hvac", "0xFFFF"),
                Err(Error::NotFound)
            );
            let result = clear(&harness);
            assert!(
                matches!(result, Err(Error::Storage(_))),
                "expected a snapshot write error, got {result:?}"
            );
        }
        _ => panic!("unknown clear test phase: {phase}"),
    }
    println!("\n{CHILD_COMPLETE}");
    if phase == "clear" {
        // Restart without giving a destructor a chance to persist the clear.
        std::process::exit(0);
    }
}

fn assert_fault_statuses(harness: &TestHarness, expected: [bool; 3]) {
    for ((path, code), active) in [
        ("hvac", "0x7001"),
        ("hvac", BLOWER_CODE),
        ("ivi", DISPLAY_CODE),
    ]
    .into_iter()
    .zip(expected)
    {
        let (fault, _) = harness.manager.get_fault(path, code).unwrap();
        let status = fault.typed_status.unwrap();
        assert_eq!(
            status.test_failed,
            Some(active),
            "{path}/{code}: test_failed"
        );
        assert_eq!(
            status.confirmed_dtc,
            Some(active),
            "{path}/{code}: confirmed_dtc"
        );
    }
}
