//==================================================================================================
// Import
//==================================================================================================
// Import Components from the Standard Library======================================================
use std::ffi::{c_char, c_int, c_long, c_void};

//==================================================================================================
// Data
//==================================================================================================
// Declare the Inputs and Results of One Update with Five Outputs===================================
#[repr(C)]
pub struct Batch {
    // Define the Key of the Input Pair=============================================================
    pub pair: c_long,

    // Define the Two Inputs in the Order of the Pair===============================================
    pub inputs: [f64; 2],

    // Define the Keys of the Five Outputs==========================================================
    pub keys: [c_long; 5],

    // Define the Five Output Values================================================================
    pub values: [f64; 5],
}

//==================================================================================================
// Foreign Functions
//==================================================================================================
// Declare the Functions of Gluid and of the C Interface of the Static CoolProp Library=============
unsafe extern "C" {
    pub fn gluid_state_new(
        backend: *const c_char,
        fluid: *const c_char,
        errcode: *mut c_long,
        message: *mut c_char,
        length: c_long,
    ) -> *mut c_void;

    pub fn gluid_state_free(state: *mut c_void);

    pub fn gluid_state_update(
        state: *mut c_void,
        pair: c_long,
        value1: f64,
        value2: f64,
        errcode: *mut c_long,
        message: *mut c_char,
        length: c_long,
    );

    pub fn gluid_state_update_and_5_out(
        state: *mut c_void,
        batch: *mut Batch,
        errcode: *mut c_long,
        message: *mut c_char,
        length: c_long,
    );

    pub fn gluid_state_specify_phase(
        state: *mut c_void,
        phase: *const c_char,
        errcode: *mut c_long,
        message: *mut c_char,
        length: c_long,
    );

    pub fn gluid_state_unspecify_phase(
        state: *mut c_void,
        errcode: *mut c_long,
        message: *mut c_char,
        length: c_long,
    );

    pub fn gluid_state_keyed_output(
        state: *mut c_void,
        key: c_long,
        errcode: *mut c_long,
        message: *mut c_char,
        length: c_long,
    ) -> f64;

    pub fn gluid_state_first_partial_deriv(
        state: *mut c_void,
        of: c_long,
        wrt: c_long,
        constant: c_long,
        errcode: *mut c_long,
        message: *mut c_char,
        length: c_long,
    ) -> f64;

    pub fn gluid_state_first_two_phase_deriv(
        state: *mut c_void,
        of: c_long,
        wrt: c_long,
        constant: c_long,
        errcode: *mut c_long,
        message: *mut c_char,
        length: c_long,
    ) -> f64;

    pub fn get_param_index(param: *const c_char) -> c_long;

    pub fn get_input_pair_index(pair: *const c_char) -> c_long;

    pub fn get_fluid_param_string_len(fluid: *const c_char, param: *const c_char) -> c_long;

    pub fn get_fluid_param_string(
        fluid: *const c_char,
        param: *const c_char,
        output: *mut c_char,
        length: c_int,
    ) -> c_long;
}
