//==================================================================================================
// Import
//==================================================================================================
// Import Components from the Standard Library======================================================
use std::env;
use std::process::Command;
use std::sync::Barrier;
use std::thread;

// Import the Interface to Test=====================================================================
use gluid::{AbstractState, Output, Pair};

//==================================================================================================
// Constants
//==================================================================================================
// Define the Variable That Marks a Child Process===================================================
const CHILD: &str = "GLUID_FIRST_USE_CHILD";

// Define the Number of Threads Making Their First Calls at Once====================================
const THREADS: usize = 8;

// Define the Number of Fresh Processes=============================================================
const PROCESSES: usize = 100;

// Define the Name of the Test That a Child Process Runs============================================
const NAME: &str = "first_calls_from_many_threads_do_not_crash";

//==================================================================================================
// Function Name: use_from_many_threads
//   Description: Create states and solve them by Newton steps on many threads at once
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
fn use_from_many_threads() {
    let barrier = Barrier::new(THREADS);
    thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                barrier.wait();
                let mut state = AbstractState::new("Nitrogen").expect("nitrogen exists");
                state
                    .set_state(Pair::PressureTemperature, 1.0e6, 350.0)
                    .expect("the state is valid");
                let enthalpy = state
                    .get_output(Output::Enthalpy)
                    .expect("the enthalpy exists");

                // Flash Once and Then Solve from That State========================================
                for pressure in [1.0e6, 1.1e6] {
                    state
                        .get_flow_state(pressure, enthalpy, true)
                        .expect("the flow state exists");
                }
            });
        }
    });
}

//==================================================================================================
// Function Name: first_calls_from_many_threads_do_not_crash
//   Description: Run this test again in fresh processes and check that each of them succeeds
//     Edit Date: Dec 28th, 2026.
//==================================================================================================
#[test]
fn first_calls_from_many_threads_do_not_crash() {
    // Make the First Calls in a Child Process======================================================
    if env::var_os(CHILD).is_some() {
        use_from_many_threads();
        return;
    }

    // Start the Child Processes One after Another Since Busy Cores Hide the Crash==================
    let program = env::current_exe().expect("the test has a path");
    for process in 0..PROCESSES {
        let output = Command::new(&program)
            .args(["--exact", NAME])
            .env(CHILD, "1")
            .output()
            .expect("the child process starts");
        let report = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && report.contains("1 passed"),
            "process {process} ended with {}\n{report}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
