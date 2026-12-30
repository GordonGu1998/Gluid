#![doc = include_str!("../README.md")]

//==================================================================================================
// Modules
//==================================================================================================
// Declare the Raw Interface of the Static CoolProp Library=========================================
mod ffi;

// Declare the Mixture Properties of a Film Fluid===================================================
mod mixture;

// Declare the Phase Data and the Phase Boundaries of a Fluid=======================================
mod phase;

// Re-Export the Records of the Mixture Properties==================================================
pub use mixture::{FlowState, StateMemory, ThermalState};
pub use phase::{MeltingLine, MeltingLineKind, Phase, PhaseBoundary, PhaseData, SublimationLine};

//==================================================================================================
// Import
//==================================================================================================
// Import Components from the Standard Library======================================================
use std::ffi::{CStr, CString, c_char, c_int, c_long, c_void};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{OnceLock, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

// Import the Raw Interface of the Static CoolProp Library==========================================
use crate::ffi::{
    Batch, get_fluid_param_string, get_fluid_param_string_len, get_input_pair_index,
    get_param_index, gluid_state_first_partial_deriv, gluid_state_first_two_phase_deriv,
    gluid_state_free, gluid_state_keyed_output, gluid_state_new, gluid_state_specify_phase,
    gluid_state_unspecify_phase, gluid_state_update, gluid_state_update_and_5_out,
};

//==================================================================================================
// Constants
//==================================================================================================
// Declare the Version of the CoolProp Source That Is Linked========================================
pub const COOLPROP_VERSION: &str = env!("GLUID_COOLPROP_VERSION");

// Define the Capacity of the Buffer Holding an Error Message of the Library========================
const MESSAGE_CAPACITY: usize = 512;

// Define the Backend of the Library Used for Every Pure Fluid======================================
const BACKEND: &CStr = c"HEOS";

// Define the Fluid of the State That Builds the Tables of the Library==============================
const SETUP_FLUID: &CStr = c"Nitrogen";

// Define the Names of the Input Pairs in the Order of the Pair Enumeration=========================
const PAIR_NAME: [&CStr; 4] = [c"PT_INPUTS", c"HmassP_INPUTS", c"PQ_INPUTS", c"QT_INPUTS"];

// Define the Names of the Outputs in the Order of the Output Enumeration===========================
const OUTPUT_NAME: [&CStr; 15] = [
    c"Dmass",
    c"Hmass",
    c"Cpmass",
    c"viscosity",
    c"conductivity",
    c"T",
    c"P",
    c"isothermal_compressibility",
    c"isobaric_expansion_coefficient",
    c"pcrit",
    c"Tcrit",
    c"Tmin",
    c"Ttriple",
    c"ptriple",
    c"Prandtl",
];

// Define the Name of the Input Pair of Density and Temperature=====================================
const DENSITY_TEMPERATURE_NAME: &CStr = c"DmassT_INPUTS";

// Define the Outputs Read with Each Density and Temperature Update=================================
const NEWTON_OUTPUT_NAME: [&CStr; 5] = [
    c"P",
    c"Hmass",
    c"Cvmass",
    c"isothermal_compressibility",
    c"isobaric_expansion_coefficient",
];

// Define the Names of the Highest Temperature and Pressure of the Equation of State================
const RANGE_NAME: [&CStr; 2] = [c"Tmax", c"pmax"];

// Define the Phase Imposed on the Density and Temperature Updates==================================
const GAS_PHASE: &CStr = c"phase_gas";

// Define the Name of the Phase Index That Tells a Two Phase State==================================
const PHASE_NAME: &CStr = c"Phase";

// Define the Phase Index of a Two Phase State as the Library Returns It============================
const PHASE_TWO_PHASE: f64 = 6.0;

//==================================================================================================
// Synchronization
//==================================================================================================
// Declare One Slot of the Lock on a Cache Line of Its Own==========================================
#[repr(align(128))]
struct Slot(RwLock<()>);

// Declare the Number of Slots That the Threads Share out among Them================================
const SLOTS: usize = 64;

// Declare the Lock around the Global State of the Library with One Slot for Each Thread============
static LIBRARY: [Slot; SLOTS] = [const { Slot(RwLock::new(())) }; SLOTS];

// Declare the Count That Hands the Slots to the Threads============================================
static NEXT_SLOT: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    // Keep the Slot of This Thread=================================================================
    static SLOT: usize = NEXT_SLOT.fetch_add(1, Ordering::Relaxed) % SLOTS;
}

//==================================================================================================
// Function Name: get_shared
//   Description: Take the slot of this thread shared for the calls on one state of a pure fluid
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
fn get_shared() -> RwLockReadGuard<'static, ()> {
    let slot = SLOT.with(|&slot| slot);
    LIBRARY[slot]
        .0
        .read()
        .unwrap_or_else(PoisonError::into_inner)
}

//==================================================================================================
// Function Name: get_exclusive
//   Description: Take every slot exclusive for the calls on the global state of the library
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
fn get_exclusive() -> [RwLockWriteGuard<'static, ()>; SLOTS] {
    // Take the Slots in One Order==================================================================
    std::array::from_fn(|slot| {
        LIBRARY[slot]
            .0
            .write()
            .unwrap_or_else(PoisonError::into_inner)
    })
}

//==================================================================================================
// Error Buffer
//==================================================================================================
// Declare the Buffer Receiving the Error Code and the Message of a Call============================
struct ErrorBuffer {
    // Define the Error Code Zero for a Call That Succeeded=========================================
    code: c_long,

    // Define the Message of the Error with a Terminating Zero======================================
    message: [u8; MESSAGE_CAPACITY],
}

impl ErrorBuffer {
    //==============================================================================================
    // Function Name: new
    //   Description: Create an empty buffer for a call
    //     Edit Date: Oct 15th, 2026.
    //==============================================================================================
    fn new() -> Self {
        Self {
            code: 0,
            message: [0; MESSAGE_CAPACITY],
        }
    }

    //==============================================================================================
    // Function Name: get_parts
    //   Description: Get the pointers and the length handed to a call of the library
    //     Edit Date: Oct 15th, 2026.
    //==============================================================================================
    fn get_parts(&mut self) -> (*mut c_long, *mut c_char, c_long) {
        (
            &raw mut self.code,
            self.message.as_mut_ptr().cast(),
            MESSAGE_CAPACITY as c_long,
        )
    }

    //==============================================================================================
    // Function Name: get_result
    //   Description: Turn the buffer into an error carrying the message of the library
    //     Edit Date: Oct 15th, 2026.
    //==============================================================================================
    fn get_result(&self) -> Result<(), String> {
        if self.code == 0 {
            return Ok(());
        }
        let text = CStr::from_bytes_until_nul(&self.message)
            .map(|message| message.to_string_lossy().trim().to_string())
            .unwrap_or_default();
        if text.is_empty() {
            Err(format!("CoolProp failed with the error code {}", self.code))
        } else {
            Err(text)
        }
    }
}

//==================================================================================================
// Keys
//==================================================================================================
// Declare the Input Pairs Taken by an Update of a State============================================
/// Input pair of an update, with the two values given in the order of the name.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Pair {
    // Define Pressure and Temperature in This Order================================================
    PressureTemperature,

    // Define Specific Enthalpy and Pressure in This Order==========================================
    EnthalpyPressure,

    // Define Pressure and Quality in This Order====================================================
    PressureQuality,

    // Define Quality and Temperature in This Order=================================================
    QualityTemperature,
}

// Declare the Outputs Read from a State============================================================
/// Output read from a state, in SI units.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Output {
    // Define the Density in Kilogram per Cubic Meter===============================================
    Density,

    // Define the Specific Enthalpy in Joule per Kilogram===========================================
    Enthalpy,

    // Define the Specific Heat Capacity at Constant Pressure in Joule per Kilogram per Kelvin======
    SpecificHeat,

    // Define the Dynamic Viscosity in Pascal Second================================================
    Viscosity,

    // Define the Thermal Conductivity in Watt per Meter per Kelvin=================================
    Conductivity,

    // Define the Temperature in Kelvin=============================================================
    Temperature,

    // Define the Pressure in Pascal================================================================
    Pressure,

    // Define the Isothermal Compressibility in per Pascal==========================================
    IsothermalCompressibility,

    // Define the Isobaric Expansion Coefficient in per Kelvin======================================
    IsobaricExpansion,

    // Define the Critical Pressure in Pascal=======================================================
    CriticalPressure,

    // Define the Critical Temperature in Kelvin====================================================
    CriticalTemperature,

    // Define the Lowest Temperature of the Equation of State in Kelvin=============================
    MinTemperature,

    // Define the Triple Temperature in Kelvin======================================================
    TripleTemperature,

    // Define the Triple Pressure in Pascal=========================================================
    TriplePressure,

    // Define the Prandtl Number without a Unit=====================================================
    Prandtl,
}

// Declare the Variables of a Partial Derivative====================================================
/// Variable of a state that a partial derivative is taken of, with respect to, or holds constant.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Variable {
    // Define the Density in Kilogram per Cubic Meter===============================================
    Density,

    // Define the Specific Enthalpy in Joule per Kilogram===========================================
    Enthalpy,

    // Define the Pressure in Pascal================================================================
    Pressure,

    // Define the Temperature in Kelvin=============================================================
    Temperature,
}

impl Variable {
    //==============================================================================================
    // Function Name: get_output
    //   Description: Get the output that reads the variable from a state
    //     Edit Date: Oct 19th, 2026.
    //==============================================================================================
    fn get_output(self) -> Output {
        match self {
            Self::Density => Output::Density,
            Self::Enthalpy => Output::Enthalpy,
            Self::Pressure => Output::Pressure,
            Self::Temperature => Output::Temperature,
        }
    }
}

impl Output {
    //==============================================================================================
    // Function Name: is_positive
    //   Description: Check whether the output must be greater than zero
    //     Edit Date: Oct 15th, 2026.
    //==============================================================================================
    fn is_positive(self) -> bool {
        !matches!(
            self,
            Self::Enthalpy | Self::IsothermalCompressibility | Self::IsobaricExpansion
        )
    }
}

// Declare the Integer Keys of the Library for the Pairs and the Outputs============================
struct Keys {
    // Define the Keys of the Input Pairs===========================================================
    pair: [c_long; PAIR_NAME.len()],

    // Define the Keys of the Outputs===============================================================
    output: [c_long; OUTPUT_NAME.len()],

    // Define the Key of the Phase Index============================================================
    phase: c_long,

    // Define the Key of the Pair of Density and Temperature========================================
    density_temperature: c_long,

    // Define the Keys of the Outputs of Each Density and Temperature Update========================
    newton_output: [c_long; NEWTON_OUTPUT_NAME.len()],

    // Define the Keys of the Highest Temperature and Pressure======================================
    range: [c_long; RANGE_NAME.len()],
}

//==================================================================================================
// Function Name: build_tables
//   Description: Make the library build the tables it fills on first use without any guard
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
fn build_tables(critical_pressure: c_long) -> Result<(), String> {
    // Create a State That Builds the Table of the Backends=========================================
    let mut buffer = ErrorBuffer::new();
    let (code, message, length) = buffer.get_parts();
    let (backend, name) = (BACKEND.as_ptr(), SETUP_FLUID.as_ptr());
    // Call the Library with Names That End with a Zero and with Pointers into the Buffer===========
    let handle = unsafe { gluid_state_new(backend, name, code, message, length) };
    buffer.get_result()?;

    // Read a Critical Value to Build the Settings and Name a Phase to Build the Phase Names========
    let mut buffer = ErrorBuffer::new();
    let (code, message, length) = buffer.get_parts();
    // Call the Library with a Live Handle and with Pointers into the Buffer========================
    unsafe { gluid_state_keyed_output(handle, critical_pressure, code, message, length) };
    let mut result = buffer.get_result();
    if result.is_ok() {
        // Call the Library with a Live Handle a Name That Ends with a Zero and the Buffer==========
        unsafe { gluid_state_specify_phase(handle, GAS_PHASE.as_ptr(), code, message, length) };
        result = buffer.get_result();
    }

    // Free the State Whatever the Outcome==========================================================
    // Call the Library with a Live State That Is Not Used Again====================================
    unsafe { gluid_state_free(handle) };
    result
}

//==================================================================================================
// Function Name: get_keys
//   Description: Look up the keys and build the tables of the library once under the exclusive lock
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
fn get_keys() -> Result<&'static Keys, String> {
    // Look Up Every Name Once and Keep the Result==================================================
    static KEYS: OnceLock<Result<Keys, String>> = OnceLock::new();
    let keys = KEYS.get_or_init(|| {
        let _guard = get_exclusive();
        let mut keys = Keys {
            pair: [0; PAIR_NAME.len()],
            output: [0; OUTPUT_NAME.len()],
            phase: 0,
            density_temperature: 0,
            newton_output: [0; NEWTON_OUTPUT_NAME.len()],
            range: [0; RANGE_NAME.len()],
        };
        for (key, name) in keys.pair.iter_mut().zip(PAIR_NAME) {
            // Call the Library with a Name That Ends with a Zero===================================
            *key = unsafe { get_input_pair_index(name.as_ptr()) };
            if *key < 0 {
                return Err(format!(
                    "CoolProp has no input pair {}",
                    name.to_string_lossy()
                ));
            }
        }
        // Call the Library with a Name That Ends with a Zero=======================================
        keys.density_temperature =
            unsafe { get_input_pair_index(DENSITY_TEMPERATURE_NAME.as_ptr()) };
        if keys.density_temperature < 0 {
            return Err("CoolProp has no input pair DmassT_INPUTS".to_string());
        }
        let private = keys.newton_output.iter_mut().zip(NEWTON_OUTPUT_NAME);
        for (key, name) in keys
            .output
            .iter_mut()
            .zip(OUTPUT_NAME)
            .chain(private)
            .chain(keys.range.iter_mut().zip(RANGE_NAME))
        {
            // Call the Library with a Name That Ends with a Zero===================================
            *key = unsafe { get_param_index(name.as_ptr()) };
            if *key < 0 {
                return Err(format!("CoolProp has no output {}", name.to_string_lossy()));
            }
        }
        // Call the Library with a Name That Ends with a Zero=======================================
        keys.phase = unsafe { get_param_index(PHASE_NAME.as_ptr()) };
        if keys.phase < 0 {
            return Err("CoolProp has no phase index".to_string());
        }
        // Build the Remaining Tables While No Other Call Can Run===================================
        build_tables(keys.output[Output::CriticalPressure as usize])?;
        Ok(keys)
    });

    // Return the Keys or the Message of the Failed Look Up=========================================
    keys.as_ref().map_err(Clone::clone)
}

//==================================================================================================
// Function Name: get_fluid_json
//   Description: Read the JSON description of a fluid from the library
//     Edit Date: Oct 15th, 2026.
//==================================================================================================
/// Read the JSON description of a fluid, `None` for an unknown fluid.
pub fn get_fluid_json(fluid: &str) -> Option<String> {
    // Take the Global State of the Library Exclusively=============================================
    let fluid = CString::new(fluid).ok()?;
    let _guard = get_exclusive();

    // Read the Length and Then the Text============================================================
    // Call the Library with Names That End with a Zero=============================================
    let length = unsafe { get_fluid_param_string_len(fluid.as_ptr(), c"JSON".as_ptr()) };
    if length < 0 {
        return None;
    }
    let mut buffer = vec![0u8; length as usize + 1];
    // Call the Library with a Buffer of the Length Told to It======================================
    let status = unsafe {
        get_fluid_param_string(
            fluid.as_ptr(),
            c"JSON".as_ptr(),
            buffer.as_mut_ptr().cast(),
            buffer.len() as c_int,
        )
    };
    if status == 0 {
        return None;
    }
    CStr::from_bytes_until_nul(&buffer)
        .ok()
        .map(|text| text.to_string_lossy().into_owned())
}

//==================================================================================================
// Function Name: get_handle
//   Description: Create a state of a fluid in the library under the shared lock
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
fn get_handle(fluid: &CStr) -> Result<Handle, String> {
    let mut buffer = ErrorBuffer::new();
    let (code, message, length) = buffer.get_parts();
    let handle = {
        let _guard = get_shared();
        let (backend, name) = (BACKEND.as_ptr(), fluid.as_ptr());
        // Call the Library with Names That End with a Zero and with Pointers into the Buffer=======
        unsafe { gluid_state_new(backend, name, code, message, length) }
    };
    buffer.get_result()?;
    NonNull::new(handle).ok_or_else(|| "CoolProp returned no state".to_string())
}

//==================================================================================================
// Function Name: free_handle
//   Description: Free a state in the library under the shared lock
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
fn free_handle(handle: Handle) {
    let _guard = get_shared();
    // Call the Library with a Live State That Is Not Used Again====================================
    unsafe { gluid_state_free(handle.as_ptr()) };
}

//==================================================================================================
// State
//==================================================================================================
// Declare the Pointer to a State That the Library Holds============================================
type Handle = NonNull<c_void>;

// Declare the Type of the Two Derivative Functions of the Library==================================
type DerivativeFunction = unsafe extern "C" fn(
    *mut c_void,
    c_long,
    c_long,
    c_long,
    *mut c_long,
    *mut c_char,
    c_long,
) -> f64;

// Declare the Last Update of a State to Replay It in a Copy and to Return Its Inputs===============
#[derive(Clone, Copy)]
struct Update {
    // Define the Input Pair of the Update==========================================================
    pair: Pair,

    // Define the First Value in the Order of the Pair==============================================
    value1: f64,

    // Define the Second Value in the Order of the Pair=============================================
    value2: f64,
}

// Declare the State of One Pure Fluid with the Backend HEOS========================================
/// State of one pure fluid. Cloning replays the last update on a new state.
pub struct AbstractState {
    // Define the Handle of the State in the Library================================================
    handle: Handle,

    // Define the Name of the Fluid=================================================================
    fluid: CString,

    // Define the Last Update None before the First One=============================================
    update: Option<Update>,

    // Define Whether the Fluid Has a Temperature Glide None until the First Test===================
    glide: Option<bool>,

    // Define the Temperature and Density of the Last Single Phase State as the Newton Start========
    guess: Option<(f64, f64)>,

    // Define the Fixed Points and the Range of the Fluid None until the First Read=================
    constants: Option<Constants>,
}

// Declare the Fixed Points and the Range of the Equation of State of a Fluid=======================
#[derive(Clone, Copy)]
pub(crate) struct Constants {
    // Define the Lowest and Highest Temperature in Kelvin==========================================
    pub(crate) t_min: f64,
    pub(crate) t_max: f64,

    // Define the Highest Pressure in Pascal========================================================
    pub(crate) p_max: f64,

    // Define the Critical Temperature in Kelvin and Pressure in Pascal=============================
    pub(crate) t_critical: f64,
    pub(crate) p_critical: f64,
}

//==================================================================================================
// Implementation
//==================================================================================================
impl AbstractState {
    //==============================================================================================
    // New Structure
    //==============================================================================================
    /// Create the state of a pure fluid by the name CoolProp knows it by.
    pub fn new(fluid: &str) -> Result<Self, String> {
        // Create the State of the Fluid under the Shared Lock======================================
        let fluid = CString::new(fluid).map_err(|error| error.to_string())?;
        get_keys()?;
        let handle = get_handle(&fluid)?;

        // Return the State=========================================================================
        Ok(Self {
            handle,
            fluid,
            update: None,
            glide: None,
            guess: None,
            constants: None,
        })
    }

    //==============================================================================================
    // Function Name: set_state
    //   Description: Update the state from two inputs in the order of the pair
    //     Edit Date: Dec 28th, 2026.
    //==============================================================================================
    /// Update the state from two inputs in the order of the pair. A failed update leaves the
    /// state as a new one without an update, because CoolProp refuses every later update of a
    /// state whose flash failed.
    pub fn set_state(&mut self, pair: Pair, value1: f64, value2: f64) -> Result<(), String> {
        // Update the State under the Shared Lock===================================================
        let key = get_keys()?.pair[pair as usize];
        let mut buffer = ErrorBuffer::new();
        let (code, message, length) = buffer.get_parts();
        {
            let _guard = get_shared();
            let handle = self.handle;
            // Call the Library with a Live Handle and with Pointers into the Buffer================
            unsafe {
                gluid_state_update(handle.as_ptr(), key, value1, value2, code, message, length)
            };
        }
        if let Err(error) = buffer.get_result() {
            // Replace the Handle of the Failed Update with a New One and Report the Failure========
            self.reset_handle()?;
            return Err(error);
        }

        // Keep the Update for the Inputs and the Copies============================================
        self.update = Some(Update {
            pair,
            value1,
            value2,
        });
        Ok(())
    }

    //==============================================================================================
    // Function Name: get_output
    //   Description: Read an output of the current state and return an input as given
    //     Edit Date: Oct 15th, 2026.
    //==============================================================================================
    /// Read an output, an error for a failed call or a value that is not valid.
    pub fn get_output(&mut self, output: Output) -> Result<f64, String> {
        // Take an Input Exactly as Given to the Update or Read the Output from the Library=========
        let value = match self.get_input(output) {
            Some(value) => value,
            None => self.get_computed(output)?,
        };

        // Return the Value Only If It Is a Number and Positive Where Physics Needs It==============
        if value.is_finite() && (value > 0.0 || !output.is_positive()) {
            Ok(value)
        } else {
            Err(format!(
                "CoolProp returned no valid value {value} for {output:?}"
            ))
        }
    }

    //==============================================================================================
    // Function Name: get_derivative
    //   Description: Read a first partial derivative of the current single phase state
    //     Edit Date: Dec 28th, 2026.
    //==============================================================================================
    /// Read the partial derivative of `of` with respect to `wrt` at constant `constant`, in SI
    /// units. The three variables must differ. A two-phase state is refused, because CoolProp
    /// returns a wrong value there; the derivative also jumps across the saturation lines.
    /// [`AbstractState::get_flow_state`] reads the density slope in every region.
    pub fn get_derivative(
        &mut self,
        of: Variable,
        wrt: Variable,
        constant: Variable,
    ) -> Result<f64, String> {
        // Refuse Variables That Repeat=============================================================
        if of == wrt || of == constant || wrt == constant {
            return Err(format!(
                "The derivative of {of:?} with respect to {wrt:?} at constant {constant:?} \
                 needs three different variables"
            ));
        }

        // Refuse a Two Phase State=================================================================
        let keys = get_keys()?;
        if self.get_keyed(keys.phase)? == PHASE_TWO_PHASE {
            return Err("CoolProp has no single phase derivative of a two-phase state".to_string());
        }

        // Read the Derivative of the Library=======================================================
        self.get_library_derivative(gluid_state_first_partial_deriv, [of, wrt, constant])
    }

    //==============================================================================================
    // Function Name: get_two_phase_slope
    //   Description: Read the density slope at constant enthalpy from the two phase derivative
    //     Edit Date: Dec 28th, 2026.
    //==============================================================================================
    /// Read d(density)/d(pressure) at constant enthalpy of the current two-phase state in s2/m2.
    /// CoolProp assumes one saturation temperature for both phases, so the caller must use it
    /// only for a fluid without a temperature glide. Any state that is not two-phase is refused.
    fn get_two_phase_slope(&mut self) -> Result<f64, String> {
        // Refuse a State That Is Not Two Phase=====================================================
        let keys = get_keys()?;
        if self.get_keyed(keys.phase)? != PHASE_TWO_PHASE {
            return Err(
                "The state is not two-phase; use get_derivative for a single phase state"
                    .to_string(),
            );
        }

        // Read the Derivative of the Library=======================================================
        self.get_library_derivative(
            gluid_state_first_two_phase_deriv,
            [Variable::Density, Variable::Pressure, Variable::Enthalpy],
        )
    }

    //==============================================================================================
    // Function Name: get_library_derivative
    //   Description: Read a derivative by one of the two derivative functions of the library
    //     Edit Date: Dec 28th, 2026.
    //==============================================================================================
    fn get_library_derivative(
        &mut self,
        function: DerivativeFunction,
        variables: [Variable; 3],
    ) -> Result<f64, String> {
        // Read the Derivative under the Shared Lock================================================
        let keys = get_keys()?;
        let [of, wrt, constant] =
            variables.map(|variable| keys.output[variable.get_output() as usize]);
        let mut buffer = ErrorBuffer::new();
        let (code, message, length) = buffer.get_parts();
        let value = {
            let _guard = get_shared();
            let handle = self.handle.as_ptr();
            // Call the Library with a Live Handle and with Pointers into the Buffer================
            unsafe { function(handle, of, wrt, constant, code, message, length) }
        };
        buffer.get_result()?;

        // Return the Value Only If It Is a Number==================================================
        if value.is_finite() {
            Ok(value)
        } else {
            Err(format!(
                "CoolProp returned no valid value {value} for the derivative of {:?}",
                variables[0]
            ))
        }
    }

    //==============================================================================================
    // Function Name: get_computed
    //   Description: Read an output of the current state from the library under the shared lock
    //     Edit Date: Oct 15th, 2026.
    //==============================================================================================
    fn get_computed(&mut self, output: Output) -> Result<f64, String> {
        let key = get_keys()?.output[output as usize];
        self.get_keyed(key)
    }

    //==============================================================================================
    // Function Name: get_keyed
    //   Description: Read a parameter of the current state by its key under the shared lock
    //     Edit Date: Dec 25th, 2026.
    //==============================================================================================
    fn get_keyed(&mut self, key: c_long) -> Result<f64, String> {
        let mut buffer = ErrorBuffer::new();
        let (code, message, length) = buffer.get_parts();
        let value = {
            let _guard = get_shared();
            // Call the Library with a Live Handle and with Pointers into the Buffer================
            unsafe { gluid_state_keyed_output(self.handle.as_ptr(), key, code, message, length) }
        };
        buffer.get_result()?;
        Ok(value)
    }

    //==============================================================================================
    // Function Name: get_density_temperature_outputs
    //   Description: Update from density and temperature and read five outputs at once
    //     Edit Date: Dec 25th, 2026.
    //==============================================================================================
    fn get_density_temperature_outputs(
        &mut self,
        rho: f64,
        t: f64,
        with_phase: bool,
    ) -> Result<[f64; 5], String> {
        // Read the Phase Index in Place of the Expansion Coefficient on Request====================
        let keys = get_keys()?;
        let mut outputs = keys.newton_output;
        if with_phase {
            outputs[4] = keys.phase;
        }

        // Update and Read under One Shared Lock====================================================
        let mut batch = Batch {
            pair: keys.density_temperature,
            inputs: [rho, t],
            keys: outputs,
            values: [f64::NAN; 5],
        };
        let mut buffer = ErrorBuffer::new();
        let (code, message, length) = buffer.get_parts();
        {
            let _guard = get_shared();
            let handle = self.handle;
            // Call the Library with a Live Handle and with Pointers to the Batch and the Buffer====
            unsafe {
                gluid_state_update_and_5_out(handle.as_ptr(), &mut batch, code, message, length)
            };
        }
        self.update = None;

        // Replace a State Whose Update Failed with a New One=======================================
        let result = buffer.get_result();
        if result.is_err() || batch.values.iter().any(|value| !value.is_finite()) {
            self.reset_handle()?;
            result?;
            return Err(format!(
                "CoolProp has no state at density {rho} and temperature {t}"
            ));
        }
        Ok(batch.values)
    }

    //==============================================================================================
    // Function Name: set_gas_phase
    //   Description: Impose the gas phase on later updates or release it
    //     Edit Date: Dec 25th, 2026.
    //==============================================================================================
    fn set_gas_phase(&mut self, imposed: bool) -> Result<(), String> {
        let mut buffer = ErrorBuffer::new();
        let (code, message, length) = buffer.get_parts();
        {
            let _guard = get_shared();
            let handle = self.handle;
            // Call the Library with a Live Handle a Name That Ends with a Zero and the Buffer======
            unsafe {
                if imposed {
                    gluid_state_specify_phase(
                        handle.as_ptr(),
                        GAS_PHASE.as_ptr(),
                        code,
                        message,
                        length,
                    )
                } else {
                    gluid_state_unspecify_phase(handle.as_ptr(), code, message, length)
                }
            };
        }

        // Replace a State That Keeps an Imposed Phase with a New One===============================
        let result = buffer.get_result();
        if result.is_err() && !imposed {
            self.reset_handle()?;
        }
        result
    }

    //==============================================================================================
    // Function Name: get_constants
    //   Description: Read the fixed points and the range of the fluid once per state
    //     Edit Date: Dec 19th, 2026.
    //==============================================================================================
    pub(crate) fn get_constants(&mut self) -> Result<Constants, String> {
        // Return the Stored Constants of an Earlier Read===========================================
        if let Some(constants) = self.constants {
            return Ok(constants);
        }

        // Read the Range of the Equation of State and the Critical Point===========================
        let keys = get_keys()?;
        let constants = Constants {
            t_min: self.get_output(Output::MinTemperature)?,
            t_max: self.get_keyed(keys.range[0])?,
            p_max: self.get_keyed(keys.range[1])?,
            t_critical: self.get_output(Output::CriticalTemperature)?,
            p_critical: self.get_output(Output::CriticalPressure)?,
        };
        self.constants = Some(constants);
        Ok(constants)
    }

    //==============================================================================================
    // Function Name: reset_handle
    //   Description: Replace the handle with a new state of the fluid without an update
    //     Edit Date: Dec 19th, 2026.
    //==============================================================================================
    fn reset_handle(&mut self) -> Result<(), String> {
        let fresh = get_handle(&self.fluid)?;
        free_handle(std::mem::replace(&mut self.handle, fresh));
        self.update = None;
        Ok(())
    }

    //==============================================================================================
    // Function Name: get_input
    //   Description: Return the output that was an input of the last update
    //     Edit Date: Oct 15th, 2026.
    //==============================================================================================
    fn get_input(&self, output: Output) -> Option<f64> {
        let update = self.update?;
        match (update.pair, output) {
            (Pair::PressureTemperature, Output::Pressure) => Some(update.value1),
            (Pair::PressureTemperature, Output::Temperature) => Some(update.value2),
            (Pair::EnthalpyPressure, Output::Enthalpy) => Some(update.value1),
            (Pair::EnthalpyPressure, Output::Pressure) => Some(update.value2),
            (Pair::PressureQuality, Output::Pressure) => Some(update.value1),
            (Pair::QualityTemperature, Output::Temperature) => Some(update.value2),
            _ => None,
        }
    }
}

//==================================================================================================
// Threads
//==================================================================================================
// Send a State between Threads as the Only Owner of Its Object=====================================
unsafe impl Send for AbstractState {}

// Share a State between Threads as Only Exclusive References Reach Its Object======================
unsafe impl Sync for AbstractState {}

//==================================================================================================
// Copy
//==================================================================================================
impl Clone for AbstractState {
    //==============================================================================================
    // Function Name: clone
    //   Description: Create a new state of the fluid in the same state as the original
    //     Edit Date: Dec 28th, 2026.
    //==============================================================================================
    fn clone(&self) -> Self {
        let name = self.fluid.to_string_lossy();
        let mut copy = Self::new(&name).expect("the fluid of a valid state exists");
        copy.glide = self.glide;
        copy.guess = self.guess;
        copy.constants = self.constants;
        if let Some(update) = self.update {
            let Update {
                pair,
                value1,
                value2,
            } = update;

            // Solve a State That the Flash Refuses from Its Temperature and Density================
            let copied = copy.set_state(pair, value1, value2).is_ok()
                || (pair == Pair::EnthalpyPressure && copy.set_guessed_state(value1, value2));
            assert!(copied, "the last update of a valid state is valid");
        }
        copy
    }
}

//==================================================================================================
// Release
//==================================================================================================
impl Drop for AbstractState {
    //==============================================================================================
    // Function Name: drop
    //   Description: Free the state in the library under the shared lock
    //     Edit Date: Dec 25th, 2026.
    //==============================================================================================
    fn drop(&mut self) {
        free_handle(self.handle);
    }
}

//==================================================================================================
// Tests
//==================================================================================================
// Read the Tests of the Private Items from the Test Package========================================
#[cfg(test)]
#[path = "../gluid-tests/unit/lock.rs"]
mod tests;
