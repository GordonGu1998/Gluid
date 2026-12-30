//==================================================================================================
// Import
//==================================================================================================
// Import the State and Its Enumerations from the Crate Root========================================
use crate::{AbstractState, Constants, Output, PHASE_TWO_PHASE, Pair, Update, Variable};

//==================================================================================================
// Constants
//==================================================================================================
// Define the Void Fraction Where the Mixture Viscosity Model Changes Its Branch====================
const VOID_FRACTION_SWITCH: f64 = 0.3;

// Define the Relative Pressure Step of the Saturation Slopes of a Fluid with a Glide===============
const SLOPE_STEP_RATIO: f64 = 1.0e-5;

// Define the Pressure Ratio of the Glide Test to the Critical Pressure=============================
const GLIDE_PRESSURE_RATIO: f64 = 0.5;

// Define the Relative Temperature Gap above Which a Fluid Has a Glide==============================
const GLIDE_TOLERANCE: f64 = 1.0e-6;

// Define the Relative Distance inside the Range at Which a Limited Enthalpy Is Placed==============
const EDGE_MARGIN: f64 = 1.0e-4;

// Define the Most Times the Edge of the Range Is Read from the Message and Tried===================
const LIMIT_ATTEMPTS: usize = 4;

// Define the Temperature Ratio to the Critical Point above Which a Fluid with a Glide Is a Gas=====
const GLIDE_HOT_RATIO: f64 = 1.1;

// Define the Most Updates of One Newton Solution from the Last State===============================
const NEWTON_UPDATES: usize = 8;

// Define the Relative Newton Step of Temperature and Density That Ends the Solution================
const NEWTON_TOLERANCE: f64 = 1.0e-11;

//==================================================================================================
// Types
//==================================================================================================
// Declare the Flow Properties of a Film Fluid at a Pressure and an Enthalpy========================
/// Density, viscosity and density slope of a film fluid at a pressure and a static enthalpy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowState {
    // Define the Density in Kilogram per Cubic Meter===============================================
    pub density: f64,

    // Define the Dynamic Viscosity in Pascal Second================================================
    pub viscosity: f64,

    // Define the Density Slope in Second Squared per Meter Squared None If Not Requested===========
    pub density_slope: Option<f64>,

    // Define Whether the Enthalpy Was Limited to the Range of the Equation of State================
    pub limited: bool,
}

// Declare the Thermal Properties of a Film Fluid at a Pressure and an Enthalpy=====================
/// Conductivity, specific heat and temperature of a film fluid at a pressure and a static
/// enthalpy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThermalState {
    // Define the Thermal Conductivity in Watt per Meter per Kelvin=================================
    pub conductivity: f64,

    // Define the Specific Heat Capacity at Constant Pressure in Joule per Kilogram per Kelvin======
    pub specific_heat: f64,

    // Define the Temperature in Kelvin=============================================================
    pub temperature: f64,

    // Define the Temperature Slope with the Enthalpy in Kelvin Kilogram per Joule==================
    pub temperature_slope: f64,

    // Define Whether the Enthalpy Was Limited to the Range of the Equation of State================
    pub limited: bool,
}

// Declare the Starting Values of Repeated Property Calls===========================================
/// Starting values for repeated property calls at nearby states.
///
/// Keep one memory for each series of nearby states and pass it to
/// [`AbstractState::get_flow_state_with`] and [`AbstractState::get_thermal_state_with`]. The next
/// call then starts the equation of state from the temperature and density of the last one, and a
/// thermal call at an unchanged pressure reads the saturated properties back instead of flashing
/// them again. Use a memory with one fluid only.
#[derive(Clone, Copy, Debug, Default)]
pub struct StateMemory {
    // Define the Temperature and Density of the Last Single Phase State============================
    guess: Option<(f64, f64)>,

    // Define the Saturated Properties at the Pressure of the Last Lookup===========================
    dome: Option<ThermalDome>,
}

// Declare the Thermal Properties of a Saturated Phase==============================================
#[derive(Clone, Copy, Debug)]
struct SaturatedPhase {
    conductivity: f64,
    specific_heat: f64,
    temperature: f64,
}

// Declare the Saturation Lines at a Pressure as Far as a Thermal State Needed Them=================
#[derive(Clone, Copy, Debug)]
struct ThermalDome {
    // Define the Pressure in Pascal That the Values Belong to======================================
    pressure: f64,

    // Define the Saturated Enthalpies with the Vapor Side Only after a Lookup beyond the Liquid====
    h_liquid: f64,
    h_vapor: Option<f64>,

    // Define the Liquid and the Vapor Only after a Lookup inside the Dome==========================
    phases: Option<[SaturatedPhase; 2]>,
}

// Declare the Saturated Liquid and Vapor Properties at a Pressure==================================
#[derive(Clone, Copy)]
struct Saturation {
    h_liquid: f64,
    h_vapor: f64,
    rho_liquid: f64,
    rho_vapor: f64,
}

// Declare the Region of a State from Its Pressure and Enthalpy=====================================
enum Region {
    SinglePhase,
    TwoPhase(Saturation),
}

//==================================================================================================
// Mixture Rules
//==================================================================================================
//==================================================================================================
// Function Name: get_quality
//   Description: Calculate the mixture quality from the enthalpies per Arauz and San Andres
//     Edit Date: Nov 18th, 2026.
//==================================================================================================
fn get_quality(h: f64, h_liquid: f64, h_vapor: f64) -> f64 {
    // Interpolate the Enthalpy Linearly between the Saturated Liquid and the Saturated Vapor=======
    (h - h_liquid) / (h_vapor - h_liquid)
}

//==================================================================================================
// Function Name: get_mixture_density
//   Description: Calculate the mixture density from the quality per Arauz and San Andres
//     Edit Date: Nov 18th, 2026.
//==================================================================================================
fn get_mixture_density(quality: f64, rho_liquid: f64, rho_vapor: f64) -> f64 {
    // Add the Specific Volumes of the Two Phases Weighted by the Mass Fractions====================
    1.0 / (quality / rho_vapor + (1.0 - quality) / rho_liquid)
}

//==================================================================================================
// Function Name: get_void_fraction
//   Description: Calculate the void fraction from the quality per Arauz and San Andres
//     Edit Date: Nov 18th, 2026.
//==================================================================================================
fn get_void_fraction(quality: f64, rho_liquid: f64, rho_vapor: f64) -> f64 {
    // Convert the Mass Fraction of the Vapor into Its Volume Fraction==============================
    quality / (quality + (1.0 - quality) * rho_vapor / rho_liquid)
}

//==================================================================================================
// Function Name: get_mixture_conductivity
//   Description: Calculate the mixture thermal conductivity with the reciprocal law in the quality
//     Edit Date: Nov 18th, 2026.
//==================================================================================================
fn get_mixture_conductivity(quality: f64, k_liquid: f64, k_vapor: f64) -> f64 {
    // Add the Reciprocal Conductivities of the Two Phases Weighted by the Mass Fractions===========
    1.0 / (quality / k_vapor + (1.0 - quality) / k_liquid)
}

//==================================================================================================
// Function Name: get_mixture_specific_heat
//   Description: Calculate the mixture specific heat as the quality weighted saturated mean
//     Edit Date: Nov 18th, 2026.
//==================================================================================================
fn get_mixture_specific_heat(quality: f64, c_liquid: f64, c_vapor: f64) -> f64 {
    quality * c_vapor + (1.0 - quality) * c_liquid
}

//==================================================================================================
// Function Name: get_mixture_viscosity
//   Description: Calculate the mixture viscosity per Arauz and San Andres
//     Edit Date: Nov 18th, 2026.
//==================================================================================================
fn get_mixture_viscosity(
    quality: f64,
    void_fraction: f64,
    rho_liquid: f64,
    rho_vapor: f64,
    mu_liquid: f64,
    mu_vapor: f64,
) -> f64 {
    if void_fraction <= VOID_FRACTION_SWITCH {
        // Apply the Dilute Suspension Model for Void Fractions up to Three Tenths==================
        let ratio = mu_vapor / mu_liquid;

        mu_liquid * (1.0 + 2.5 * (ratio + 0.4) / (ratio + 1.0) * void_fraction)
    } else {
        // Calculate the Quality and the Viscosity at the Void Fraction of Three Tenths=============
        let quality_plus = VOID_FRACTION_SWITCH
            / (VOID_FRACTION_SWITCH + (1.0 - VOID_FRACTION_SWITCH) * rho_liquid / rho_vapor);
        let mu_plus =
            (1.3 * mu_liquid * mu_liquid + 1.75 * mu_liquid * mu_vapor) / (mu_liquid + mu_vapor);
        let inv_mu_plus = 1.0 / mu_plus;

        // Interpolate the Reciprocal Viscosity between Three Tenths Void Fraction and the Vapor====
        (quality_plus - 1.0)
            / ((quality_plus / mu_vapor - inv_mu_plus) + quality * (inv_mu_plus - 1.0 / mu_vapor))
    }
}

//==================================================================================================
// Function Name: get_limited_enthalpy
//   Description: Read the edge of the enthalpy range from a flash error and limit the enthalpy
//     Edit Date: Nov 18th, 2026.
//==================================================================================================
fn get_limited_enthalpy(message: &str, enthalpy: f64) -> Option<f64> {
    // Read the Molar Enthalpy That Was Refused and the Edge of the Range from the Message==========
    let number_after = |key: &str| -> Option<f64> {
        let tail = &message[message.find(key)? + key.len()..];
        let end = tail
            .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
            .unwrap_or(tail.len());
        tail[..end].parse().ok()
    };
    let refused = number_after("Hmolar [")?;
    let (edge, inside) = if message.contains("is below the minimum value of") {
        (number_after("minimum value of ")?, 1.0)
    } else if message.contains("is above the maximum value of") {
        (number_after("maximum value of ")?, -1.0)
    } else {
        return None;
    };

    // Convert the Edge to Joules per Kilogram with the Ratio of the Two Enthalpies=================
    if refused == 0.0 || !(enthalpy / refused).is_finite() {
        return None;
    }
    let limit = edge * (enthalpy / refused);
    Some(limit + inside * EDGE_MARGIN * limit.abs().max(1.0))
}

//==================================================================================================
// Film Fluid Properties
//==================================================================================================
impl AbstractState {
    //==============================================================================================
    // Function Name: get_flow_state
    //   Description: Calculate the density viscosity and on request the density slope
    //     Edit Date: Nov 18th, 2026.
    //==============================================================================================
    /// Read the density, the viscosity and, if `with_slope` is set, the slope of the density with
    /// the pressure at constant enthalpy, all in SI units, at a pressure and a static enthalpy.
    ///
    /// A single-phase state returns the CoolProp properties. A two-phase state is the homogeneous
    /// mixture of the saturated liquid and vapor: the quality follows from the enthalpy, the
    /// density from the specific volumes, the viscosity from the model of Arauz and San Andres.
    ///
    /// The slope of a single-phase state is CoolProp's derivative at constant enthalpy. In the
    /// two-phase region it is CoolProp's two-phase derivative (Thorade and Saadat, 2013), which
    /// assumes a pure fluid with one saturation temperature. It is used only for a fluid without a
    /// temperature glide and a saturation temperature at or above the lowest temperature of the
    /// equation of state. Otherwise (air, or a state below the triple point) the slope follows
    /// from central differences of the saturated properties. The saturation lines belong to the
    /// two-phase region (quality 0 and 1), and the slope jumps across them.
    ///
    /// An enthalpy that CoolProp refuses at the edge of the range of the equation of state is
    /// moved just inside that edge, and `limited` is set. The call changes the current state.
    pub fn get_flow_state(
        &mut self,
        pressure: f64,
        enthalpy: f64,
        with_slope: bool,
    ) -> Result<FlowState, String> {
        // Skip the Saturation Lookup of a State Hotter Than the Dome of the Fluid==================
        if let Some(state) = self.get_hot_flow_state(pressure, enthalpy, with_slope) {
            return Ok(state);
        }
        self.get_flow_state_by_region(pressure, enthalpy, with_slope)
    }

    //==============================================================================================
    // Function Name: get_flow_state_with
    //   Description: Calculate the flow state from the starting values of a memory
    //     Edit Date: Dec 30th, 2026.
    //==============================================================================================
    /// Read the flow state as [`AbstractState::get_flow_state`] does, starting from the
    /// temperature and density kept in the memory. The two agree within the tolerance of the
    /// iteration.
    pub fn get_flow_state_with(
        &mut self,
        memory: &mut StateMemory,
        pressure: f64,
        enthalpy: f64,
        with_slope: bool,
    ) -> Result<FlowState, String> {
        // Start from the Memory If It Holds a State================================================
        self.guess = memory.guess.or(self.guess);
        let state = self.get_flow_state(pressure, enthalpy, with_slope);
        memory.guess = self.guess;
        state
    }

    //==============================================================================================
    // Function Name: get_flow_state_by_region
    //   Description: Calculate the flow state after the saturation lookup of the region
    //     Edit Date: Nov 24th, 2026.
    //==============================================================================================
    fn get_flow_state_by_region(
        &mut self,
        pressure: f64,
        enthalpy: f64,
        with_slope: bool,
    ) -> Result<FlowState, String> {
        match self.get_region(pressure, enthalpy)? {
            Region::SinglePhase => {
                // Flash the State Once and Read Only the Requested Properties======================
                let limited = self.set_enthalpy_pressure(enthalpy, pressure)?;
                self.get_single_phase_flow(limited, with_slope)
            }

            Region::TwoPhase(saturation) => {
                // Blend the Densities and Calculate the Void Fraction==============================
                let quality = get_quality(enthalpy, saturation.h_liquid, saturation.h_vapor);
                let density =
                    get_mixture_density(quality, saturation.rho_liquid, saturation.rho_vapor);
                let void_fraction =
                    get_void_fraction(quality, saturation.rho_liquid, saturation.rho_vapor);

                // Read the Saturated Viscosities Only for Two Phase States=========================
                self.set_state(Pair::PressureQuality, pressure, 1.0)?;
                let mu_vapor = self.get_output(Output::Viscosity)?;
                self.set_state(Pair::PressureQuality, pressure, 0.0)?;
                let mu_liquid = self.get_output(Output::Viscosity)?;

                // Blend the Viscosities============================================================
                let viscosity = get_mixture_viscosity(
                    quality,
                    void_fraction,
                    saturation.rho_liquid,
                    saturation.rho_vapor,
                    mu_liquid,
                    mu_vapor,
                );

                // Read the Density Slope at Constant Enthalpy on Request===========================
                let density_slope = if with_slope {
                    Some(self.get_two_phase_slope_of(pressure, quality, &saturation)?)
                } else {
                    None
                };

                Ok(FlowState {
                    density,
                    viscosity,
                    density_slope,
                    limited: false,
                })
            }
        }
    }

    //==============================================================================================
    // Function Name: get_thermal_state
    //   Description: Calculate the thermal conductivity specific heat and temperature of a state
    //     Edit Date: Dec 28th, 2026.
    //==============================================================================================
    /// Read the thermal conductivity, the specific heat, the temperature and the slope of the
    /// temperature with the enthalpy, all in SI units, at a pressure and a static enthalpy.
    ///
    /// A single-phase state returns the CoolProp properties and the slope `1 / c_p`. A
    /// two-phase state is the homogeneous mixture of the saturated liquid and vapor: the
    /// conductivity follows the reciprocal law in the quality, the specific heat the quality
    /// weighted mean without latent heat. For a pure fluid the temperature is the saturation
    /// temperature and the slope is zero. For a fluid with a temperature glide (air) the
    /// temperature runs linearly in the quality from the bubble to the dew point, with the slope
    /// of that line against the enthalpy. A limited enthalpy sets `limited` as in
    /// [`AbstractState::get_flow_state`]. The call changes the current state.
    pub fn get_thermal_state(
        &mut self,
        pressure: f64,
        enthalpy: f64,
    ) -> Result<ThermalState, String> {
        // Skip the Saturation Lookup of a State Hotter Than the Dome of the Fluid==================
        if let Some(limited) = self.set_hot_state(pressure, enthalpy) {
            return self.get_single_phase_thermal(limited);
        }
        self.get_thermal_state_by_region(pressure, enthalpy)
    }

    //==============================================================================================
    // Function Name: get_thermal_state_with
    //   Description: Calculate the thermal state from the starting values of a memory
    //     Edit Date: Dec 30th, 2026.
    //==============================================================================================
    /// Read the thermal state as [`AbstractState::get_thermal_state`] does, starting from the
    /// temperature, density and saturated properties kept in the memory. The two agree within the
    /// tolerance of the iteration, and exactly inside the two-phase region.
    pub fn get_thermal_state_with(
        &mut self,
        memory: &mut StateMemory,
        pressure: f64,
        enthalpy: f64,
    ) -> Result<ThermalState, String> {
        // Start from the Memory If It Holds a State================================================
        self.guess = memory.guess.or(self.guess);
        let state = match self.set_hot_state(pressure, enthalpy) {
            Some(limited) => self.get_single_phase_thermal(limited),
            None => self.get_thermal_state_by_dome(pressure, enthalpy, &mut memory.dome),
        };
        memory.guess = self.guess;
        state
    }

    //==============================================================================================
    // Function Name: get_thermal_state_by_region
    //   Description: Calculate the thermal state after the saturation lookup of the region
    //     Edit Date: Dec 30th, 2026.
    //==============================================================================================
    fn get_thermal_state_by_region(
        &mut self,
        pressure: f64,
        enthalpy: f64,
    ) -> Result<ThermalState, String> {
        self.get_thermal_state_by_dome(pressure, enthalpy, &mut None)
    }

    //==============================================================================================
    // Function Name: get_thermal_state_by_dome
    //   Description: Calculate the thermal state with the saturation lines kept for its pressure
    //     Edit Date: Dec 30th, 2026.
    //==============================================================================================
    fn get_thermal_state_by_dome(
        &mut self,
        pressure: f64,
        enthalpy: f64,
        dome: &mut Option<ThermalDome>,
    ) -> Result<ThermalState, String> {
        // Flash the State Once and Read the Three Properties outside the Dome======================
        let Some((quality, latent, [liquid, vapor])) =
            self.get_thermal_dome(pressure, enthalpy, dome)?
        else {
            let limited = self.set_enthalpy_pressure(enthalpy, pressure)?;
            return self.get_single_phase_thermal(limited);
        };

        // Interpolate the Temperature in the Quality across the Glide of the Dome==================
        let (temperature, temperature_slope) = if self.get_glide()? {
            let gap = vapor.temperature - liquid.temperature;
            (liquid.temperature + quality * gap, gap / latent)
        } else {
            (vapor.temperature, 0.0)
        };

        // Blend the Conductivities and the Specific Heats==========================================
        Ok(ThermalState {
            conductivity: get_mixture_conductivity(
                quality,
                liquid.conductivity,
                vapor.conductivity,
            ),
            specific_heat: get_mixture_specific_heat(
                quality,
                liquid.specific_heat,
                vapor.specific_heat,
            ),
            temperature,
            temperature_slope,
            limited: false,
        })
    }

    //==============================================================================================
    // Function Name: get_thermal_dome
    //   Description: Read the quality the latent heat and the phases of a state inside the dome
    //     Edit Date: Dec 30th, 2026.
    //==============================================================================================
    fn get_thermal_dome(
        &mut self,
        pressure: f64,
        enthalpy: f64,
        dome: &mut Option<ThermalDome>,
    ) -> Result<Option<(f64, f64, [SaturatedPhase; 2])>, String> {
        // Skip the Saturation Lookup Where No Liquid Vapor Equilibrium Exists======================
        if pressure >= self.get_constants()?.p_critical {
            return Ok(None);
        }

        // Check the Liquid Side First to Save the Vapor Flash for Liquid States====================
        let dome = match dome {
            Some(dome) if dome.pressure == pressure => dome,
            _ => {
                self.set_state(Pair::PressureQuality, pressure, 0.0)?;
                dome.insert(ThermalDome {
                    pressure,
                    h_liquid: self.get_output(Output::Enthalpy)?,
                    h_vapor: None,
                    phases: None,
                })
            }
        };
        if enthalpy < dome.h_liquid {
            return Ok(None);
        }

        // Check the Vapor Side=====================================================================
        let is_flashed = dome.h_vapor.is_none();
        let h_vapor = match dome.h_vapor {
            Some(h_vapor) => h_vapor,
            None => {
                self.set_state(Pair::PressureQuality, pressure, 1.0)?;
                *dome.h_vapor.insert(self.get_output(Output::Enthalpy)?)
            }
        };
        if enthalpy > h_vapor {
            return Ok(None);
        }

        // Read Both Phases Starting with the Vapor That May Be the Current State===================
        let phases = match dome.phases {
            Some(phases) => phases,
            None => {
                if !is_flashed {
                    self.set_state(Pair::PressureQuality, pressure, 1.0)?;
                }
                let vapor = self.get_saturated_phase()?;
                self.set_state(Pair::PressureQuality, pressure, 0.0)?;
                let liquid = self.get_saturated_phase()?;
                *dome.phases.insert([liquid, vapor])
            }
        };

        // Return the Quality from the Enthalpy between the Two Sides===============================
        Ok(Some((
            get_quality(enthalpy, dome.h_liquid, h_vapor),
            h_vapor - dome.h_liquid,
            phases,
        )))
    }

    //==============================================================================================
    // Function Name: get_saturated_phase
    //   Description: Read the thermal properties of the saturated state just flashed
    //     Edit Date: Dec 30th, 2026.
    //==============================================================================================
    fn get_saturated_phase(&mut self) -> Result<SaturatedPhase, String> {
        Ok(SaturatedPhase {
            conductivity: self.get_output(Output::Conductivity)?,
            specific_heat: self.get_output(Output::SpecificHeat)?,
            temperature: self.get_output(Output::Temperature)?,
        })
    }

    //==============================================================================================
    // Function Name: get_region
    //   Description: Classify a state as single phase or two phase from its pressure and enthalpy
    //     Edit Date: Dec 19th, 2026.
    //==============================================================================================
    fn get_region(&mut self, pressure: f64, enthalpy: f64) -> Result<Region, String> {
        // Skip the Saturation Lookup Where No Liquid Vapor Equilibrium Exists======================
        if pressure >= self.get_constants()?.p_critical {
            return Ok(Region::SinglePhase);
        }

        // Check the Liquid Side First to Save the Vapor Flash for Liquid States====================
        self.set_state(Pair::PressureQuality, pressure, 0.0)?;
        let h_liquid = self.get_output(Output::Enthalpy)?;
        if enthalpy < h_liquid {
            return Ok(Region::SinglePhase);
        }
        let rho_liquid = self.get_output(Output::Density)?;

        // Check the Vapor Side=====================================================================
        self.set_state(Pair::PressureQuality, pressure, 1.0)?;
        let h_vapor = self.get_output(Output::Enthalpy)?;
        if enthalpy > h_vapor {
            return Ok(Region::SinglePhase);
        }
        let rho_vapor = self.get_output(Output::Density)?;

        // Return the Saturated Properties Needed to Blend the Two Phases===========================
        Ok(Region::TwoPhase(Saturation {
            h_liquid,
            h_vapor,
            rho_liquid,
            rho_vapor,
        }))
    }

    //==============================================================================================
    // Function Name: get_single_phase_flow
    //   Description: Read the flow properties of the flashed single phase state
    //     Edit Date: Nov 24th, 2026.
    //==============================================================================================
    fn get_single_phase_flow(
        &mut self,
        limited: bool,
        with_slope: bool,
    ) -> Result<FlowState, String> {
        let density = self.get_output(Output::Density)?;
        let viscosity = self.get_output(Output::Viscosity)?;
        let density_slope = if with_slope {
            Some(self.get_derivative(Variable::Density, Variable::Pressure, Variable::Enthalpy)?)
        } else {
            None
        };

        Ok(FlowState {
            density,
            viscosity,
            density_slope,
            limited,
        })
    }

    //==============================================================================================
    // Function Name: get_single_phase_thermal
    //   Description: Read the thermal properties of the flashed single phase state
    //     Edit Date: Dec 28th, 2026.
    //==============================================================================================
    fn get_single_phase_thermal(&mut self, limited: bool) -> Result<ThermalState, String> {
        let specific_heat = self.get_output(Output::SpecificHeat)?;

        Ok(ThermalState {
            conductivity: self.get_output(Output::Conductivity)?,
            specific_heat,
            temperature: self.get_output(Output::Temperature)?,
            temperature_slope: 1.0 / specific_heat,
            limited,
        })
    }

    //==============================================================================================
    // Function Name: get_hot_flow_state
    //   Description: Return the flow state of a state that lies above the dome
    //     Edit Date: Dec 28th, 2026.
    //==============================================================================================
    fn get_hot_flow_state(
        &mut self,
        pressure: f64,
        enthalpy: f64,
        with_slope: bool,
    ) -> Option<FlowState> {
        let limited = self.set_hot_state(pressure, enthalpy)?;
        self.get_single_phase_flow(limited, with_slope).ok()
    }

    //==============================================================================================
    // Function Name: set_hot_state
    //   Description: Flash a state and tell its limit flag only if it lies above the dome
    //     Edit Date: Dec 28th, 2026.
    //==============================================================================================
    fn set_hot_state(&mut self, pressure: f64, enthalpy: f64) -> Option<bool> {
        // Read the Margin of a Glide before the Flash Because the Test Changes the State===========
        let ratio = if self.get_glide().ok()? {
            GLIDE_HOT_RATIO
        } else {
            1.0
        };
        let t_hot = ratio * self.get_constants().ok()?.t_critical;

        // Leave the Neighbors of a Colder State to the Lookup to Save a Flash======================
        if self.guess.is_some_and(|(t, _)| t <= t_hot) {
            return None;
        }

        // Flash the State and Leave Every Refusal to the Lookup of the Region======================
        let limited = self.set_enthalpy_pressure(enthalpy, pressure).ok()?;

        // Accept Only a Temperature above the Critical Point Plus the Margin=======================
        let t = self.get_output(Output::Temperature).ok()?;
        (t > t_hot).then_some(limited)
    }

    //==============================================================================================
    // Function Name: get_glide
    //   Description: Test once whether the bubble and dew temperatures of the fluid differ
    //     Edit Date: Nov 18th, 2026.
    //==============================================================================================
    fn get_glide(&mut self) -> Result<bool, String> {
        // Return the Stored Result of an Earlier Test==============================================
        if let Some(glide) = self.glide {
            return Ok(glide);
        }

        // Compare the Saturated Liquid and Vapor Temperatures at One Pressure======================
        let pressure = GLIDE_PRESSURE_RATIO * self.get_output(Output::CriticalPressure)?;
        self.set_state(Pair::PressureQuality, pressure, 0.0)?;
        let t_liquid = self.get_output(Output::Temperature)?;
        self.set_state(Pair::PressureQuality, pressure, 1.0)?;
        let t_vapor = self.get_output(Output::Temperature)?;
        let glide = (t_vapor - t_liquid).abs() > GLIDE_TOLERANCE * t_liquid;

        self.glide = Some(glide);
        Ok(glide)
    }

    //==============================================================================================
    // Function Name: get_two_phase_slope_of
    //   Description: Select the density slope of a two phase state for the fluid
    //     Edit Date: Nov 18th, 2026.
    //==============================================================================================
    fn get_two_phase_slope_of(
        &mut self,
        pressure: f64,
        quality: f64,
        saturation: &Saturation,
    ) -> Result<f64, String> {
        // Differentiate the Saturated Properties Where the Library Formula Does Not Hold===========
        if self.get_glide()? {
            return self.get_saturation_slope(pressure, quality, saturation);
        }
        self.set_state(Pair::PressureQuality, pressure, quality)?;
        let t_min = self.get_output(Output::MinTemperature)?;
        if self.get_output(Output::Temperature)? < t_min {
            return self.get_saturation_slope(pressure, quality, saturation);
        }

        // Read the Two Phase Derivative of the Library=============================================
        self.get_two_phase_slope()
    }

    //==============================================================================================
    // Function Name: get_saturation_slope
    //   Description: Calculate the density slope at constant enthalpy from saturated properties
    //     Edit Date: Dec 19th, 2026.
    //==============================================================================================
    fn get_saturation_slope(
        &mut self,
        pressure: f64,
        quality: f64,
        saturation: &Saturation,
    ) -> Result<f64, String> {
        // Step Both Ways around the Pressure and Stay below the Critical Pressure==================
        let critical = self.get_constants()?.p_critical;
        let step = (SLOPE_STEP_RATIO * pressure).min(0.5 * (critical - pressure));

        // Read the Saturated Enthalpies and Specific Volumes on Both Sides=========================
        let (h_liquid_up, v_liquid_up) = self.get_saturated(pressure + step, 0.0)?;
        let (h_liquid_down, v_liquid_down) = self.get_saturated(pressure - step, 0.0)?;
        let (h_vapor_up, v_vapor_up) = self.get_saturated(pressure + step, 1.0)?;
        let (h_vapor_down, v_vapor_down) = self.get_saturated(pressure - step, 1.0)?;

        // Calculate the Slopes along the Saturation Lines by Central Differences===================
        let span = 2.0 * step;
        let d_h_liquid = (h_liquid_up - h_liquid_down) / span;
        let d_h_vapor = (h_vapor_up - h_vapor_down) / span;
        let d_v_liquid = (v_liquid_up - v_liquid_down) / span;
        let d_v_vapor = (v_vapor_up - v_vapor_down) / span;

        // Differentiate the Mixture Specific Volume at Constant Enthalpy===========================
        let v_liquid = 1.0 / saturation.rho_liquid;
        let v_vapor = 1.0 / saturation.rho_vapor;
        let d_quality = -((1.0 - quality) * d_h_liquid + quality * d_h_vapor)
            / (saturation.h_vapor - saturation.h_liquid);
        let d_volume =
            d_v_liquid + quality * (d_v_vapor - d_v_liquid) + (v_vapor - v_liquid) * d_quality;

        // Convert the Slope of the Specific Volume into That of the Density========================
        let density = get_mixture_density(quality, saturation.rho_liquid, saturation.rho_vapor);
        Ok(-density * density * d_volume)
    }

    //==============================================================================================
    // Function Name: set_enthalpy_pressure
    //   Description: Flash the enthalpy and pressure and limit a refused enthalpy to the range
    //     Edit Date: Dec 19th, 2026.
    //==============================================================================================
    pub(crate) fn set_enthalpy_pressure(
        &mut self,
        enthalpy: f64,
        pressure: f64,
    ) -> Result<bool, String> {
        // Keep the Current State When the Last Update Had the Same Inputs==========================
        let same = Some((Pair::EnthalpyPressure, enthalpy, pressure));
        if self
            .update
            .map(|last| (last.pair, last.value1, last.value2))
            == same
        {
            return Ok(false);
        }

        // Solve from the Last Single Phase State before the Flash of the Library===================
        if self.set_guessed_state(enthalpy, pressure) {
            return Ok(false);
        }

        // Move a Refused Enthalpy inside the Edge the Flash Names and Try Again====================
        let mut value = enthalpy;
        let mut limited = false;
        for attempt in 0..LIMIT_ATTEMPTS {
            match self.set_state(Pair::EnthalpyPressure, value, pressure) {
                Ok(()) => {
                    // Keep the Temperature and Density of an Unlimited State to Start the Next-----
                    self.guess = match (
                        self.get_output(Output::Temperature),
                        self.get_output(Output::Density),
                    ) {
                        (Ok(t), Ok(rho)) if !limited => Some((t, rho)),
                        _ => None,
                    };
                    return Ok(limited);
                }
                Err(message) => match get_limited_enthalpy(&message, value) {
                    Some(edge) if attempt + 1 < LIMIT_ATTEMPTS => {
                        limited = true;
                        value = edge;
                    }
                    _ => return Err(message),
                },
            }
        }
        unreachable!("The loop returns at its last attempt")
    }

    //==============================================================================================
    // Function Name: set_guessed_state
    //   Description: Solve the enthalpy and pressure by Newton steps from the last single state
    //     Edit Date: Dec 28th, 2026.
    //==============================================================================================
    pub(crate) fn set_guessed_state(&mut self, enthalpy: f64, pressure: f64) -> bool {
        // Keep the Flash of the Library without a Guess============================================
        let Some(guess) = self.guess else {
            return false;
        };
        let (Ok(has_glide), Ok(constants)) = (self.get_glide(), self.get_constants()) else {
            return false;
        };

        // Keep the Flash for a Fluid with a Glide Unless Its Last State Is Hotter Than the Dome====
        let t_hot = GLIDE_HOT_RATIO * constants.t_critical;
        if has_glide && guess.0 <= t_hot {
            return false;
        }

        // Keep the Flash beyond the Highest Pressure or If the Phase Cannot Be Imposed=============
        if pressure > constants.p_max || self.set_gas_phase(true).is_err() {
            return false;
        }

        // Solve and Release the Imposed Phase Whatever the Outcome=================================
        let solved = self.get_newton_state(enthalpy, pressure, guess, constants);
        if self.set_gas_phase(false).is_err() {
            return false;
        }
        let Some((t, rho)) = solved else {
            return false;
        };

        // Refuse a Root of a Fluid with a Glide That Is Not Hotter Than Its Dome===================
        if has_glide && t <= t_hot {
            return false;
        }

        // Refuse a Root below the Critical Temperature That the Phase Test Puts in the Dome========
        if t < constants.t_critical {
            let Ok([.., phase]) = self.get_density_temperature_outputs(rho, t, true) else {
                return false;
            };
            if phase == PHASE_TWO_PHASE {
                return false;
            }
        }

        // Keep the Solution as the Next Guess and Its Inputs as Those of the Update================
        self.guess = Some((t, rho));
        self.update = Some(Update {
            pair: Pair::EnthalpyPressure,
            value1: enthalpy,
            value2: pressure,
        });
        true
    }

    //==============================================================================================
    // Function Name: get_newton_state
    //   Description: Step temperature and density until the pressure and enthalpy match
    //     Edit Date: Dec 19th, 2026.
    //==============================================================================================
    fn get_newton_state(
        &mut self,
        enthalpy: f64,
        pressure: f64,
        (mut t, mut rho): (f64, f64),
        constants: Constants,
    ) -> Option<(f64, f64)> {
        for _ in 0..NEWTON_UPDATES {
            // Update the State and Refuse One That Is Not Mechanically Stable======================
            let [p, h, c_v, kappa, beta] =
                self.get_density_temperature_outputs(rho, t, false).ok()?;
            let p_rho = 1.0 / (rho * kappa);
            if !(p_rho > 0.0 && c_v > 0.0) {
                return None;
            }

            // Solve the Two Equations Linearized in Temperature and Density========================
            let p_t = beta / kappa;
            let h_t = c_v + p_t / rho;
            let h_rho = (p_rho - t * p_t / rho) / rho;
            let det = p_t * h_rho - p_rho * h_t;
            let (f_p, f_h) = (p - pressure, h - enthalpy);
            let d_t = (f_p * h_rho - f_h * p_rho) / det;
            let d_rho = (f_h * p_t - f_p * h_t) / det;

            // Return the Evaluated State Once the Step Is below the Tolerance======================
            if d_t.abs() <= NEWTON_TOLERANCE * t && d_rho.abs() <= NEWTON_TOLERANCE * rho {
                return Some((t, rho));
            }

            // Refuse a Step That Leaves the Range of the Equation of State=========================
            t -= d_t;
            rho -= d_rho;
            if !(t > constants.t_min && t < constants.t_max && rho > 0.0) {
                return None;
            }
        }
        None
    }

    //==============================================================================================
    // Function Name: get_saturated
    //   Description: Read the enthalpy and the specific volume of a saturated state
    //     Edit Date: Nov 18th, 2026.
    //==============================================================================================
    fn get_saturated(&mut self, pressure: f64, quality: f64) -> Result<(f64, f64), String> {
        self.set_state(Pair::PressureQuality, pressure, quality)?;
        let enthalpy = self.get_output(Output::Enthalpy)?;
        let density = self.get_output(Output::Density)?;
        Ok((enthalpy, 1.0 / density))
    }
}

//==================================================================================================
// Tests
//==================================================================================================
// Read the Tests of the Private Items from the Test Package========================================
#[cfg(test)]
#[path = "../gluid-tests/unit/mixture.rs"]
mod tests;
