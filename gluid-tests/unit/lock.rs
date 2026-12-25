//==================================================================================================
// Import
//==================================================================================================
// Import Components from the Standard Library======================================================
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

// Import the Items under Test======================================================================
use super::*;

//==================================================================================================
// Function Name: exclusive_waits_for_a_shared_holder
//   Description: Check that no global call starts while a thread holds its slot
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
#[test]
fn exclusive_waits_for_a_shared_holder() {
    // Hold the Slot of Several Threads in Turn=====================================================
    for _ in 0..4 {
        let (held, is_held) = mpsc::channel();
        let (release, is_released) = mpsc::channel();
        let (taken, is_taken) = mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(move || {
                let _guard = get_shared();
                held.send(()).unwrap();
                is_released.recv().unwrap();
            });
            is_held.recv().unwrap();
            scope.spawn(move || {
                let _guard = get_exclusive();
                taken.send(()).unwrap();
            });

            // Expect the Exclusive Call to Wait until the Holder Lets Go===========================
            let early = is_taken.recv_timeout(Duration::from_millis(100));
            release.send(()).unwrap();
            assert!(early.is_err(), "a global call ran beside a call on a state");
            is_taken.recv_timeout(Duration::from_secs(60)).unwrap();
        });
    }
}

//==================================================================================================
// Function Name: exclusive_takes_every_slot
//   Description: Check that no thread can take any slot during a global call
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
#[test]
fn exclusive_takes_every_slot() {
    let _all = get_exclusive();
    // Expect No Slot to Admit Another Holder=======================================================
    assert!(LIBRARY.iter().all(|slot| slot.0.try_read().is_err()));
}
