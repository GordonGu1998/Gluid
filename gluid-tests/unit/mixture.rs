//==================================================================================================
// Import
//==================================================================================================
// Import the Items under Test======================================================================
use super::*;

//==================================================================================================
// Function Name: glide_belongs_to_the_pseudo_pure_fluid_only
//   Description: Check the glide flag of pure fluids and of air
//     Edit Date: Nov 18th, 2026.
//==================================================================================================
#[test]
fn glide_belongs_to_the_pseudo_pure_fluid_only() {
    for (fluid, expected) in [
        ("CO2", false),
        ("Nitrogen", false),
        ("Methane", false),
        ("Ethane", false),
        ("Hydrogen", false),
        ("Helium", false),
        ("Water", false),
        ("R134a", false),
        ("Air", true),
    ] {
        let mut state = AbstractState::new(fluid).unwrap();
        assert_eq!(state.get_glide().unwrap(), expected, "{fluid}");
        assert_eq!(state.clone().glide, Some(expected), "{fluid}");
    }
}

//==================================================================================================
// Function Name: viscosity_branches_meet_at_the_switch
//   Description: Check that both branches of the mixture viscosity coincide at the switch
//     Edit Date: Nov 18th, 2026.
//==================================================================================================
#[test]
fn viscosity_branches_meet_at_the_switch() {
    let (rho_liquid, rho_vapor, mu_liquid, mu_vapor) = (800.0, 20.0, 1.0e-4, 1.5e-5);
    let quality = |void: f64| void / (void + (1.0 - void) * rho_liquid / rho_vapor);
    let below = VOID_FRACTION_SWITCH * (1.0 - 1.0e-12);
    let above = VOID_FRACTION_SWITCH * (1.0 + 1.0e-12);
    let low = get_mixture_viscosity(
        quality(below),
        below,
        rho_liquid,
        rho_vapor,
        mu_liquid,
        mu_vapor,
    );
    let high = get_mixture_viscosity(
        quality(above),
        above,
        rho_liquid,
        rho_vapor,
        mu_liquid,
        mu_vapor,
    );
    assert!((high / low - 1.0).abs() < 1e-9, "{low} {high}");
}

//==================================================================================================
// Function Name: assert_near
//   Description: Check that two values agree within a relative 1e-7
//     Edit Date: Dec 28th, 2026.
//==================================================================================================
#[track_caller]
fn assert_near(a: f64, b: f64, name: &str, at: &str) {
    assert!(
        (a - b).abs() <= 1.0e-7 * a.abs().max(b.abs()),
        "{name} {at} {a} {b}"
    );
}

//==================================================================================================
// Function Name: assert_same_flow
//   Description: Check that two ways give the same flow state or that both refuse it
//     Edit Date: Dec 28th, 2026.
//==================================================================================================
#[track_caller]
fn assert_same_flow(a: Result<FlowState, String>, b: Result<FlowState, String>, at: &str) {
    let (Ok(a), Ok(b)) = (&a, &b) else {
        return assert_eq!(a.is_ok(), b.is_ok(), "flow {at}");
    };
    assert_near(a.density, b.density, "density", at);
    assert_near(a.viscosity, b.viscosity, "viscosity", at);
    assert_eq!(a.density_slope.is_some(), b.density_slope.is_some(), "{at}");
    if let (Some(a), Some(b)) = (a.density_slope, b.density_slope) {
        assert_near(a, b, "density slope", at);
    }
    assert_eq!(a.limited, b.limited, "limited {at}");
}

//==================================================================================================
// Function Name: assert_same_thermal
//   Description: Check that two ways give the same thermal state or that both refuse it
//     Edit Date: Dec 28th, 2026.
//==================================================================================================
#[track_caller]
fn assert_same_thermal(a: Result<ThermalState, String>, b: Result<ThermalState, String>, at: &str) {
    let (Ok(a), Ok(b)) = (&a, &b) else {
        return assert_eq!(a.is_ok(), b.is_ok(), "thermal {at}");
    };
    assert_near(a.temperature, b.temperature, "temperature", at);
    assert_near(a.conductivity, b.conductivity, "conductivity", at);
    assert_near(a.specific_heat, b.specific_heat, "heat", at);
    assert_near(
        a.temperature_slope,
        b.temperature_slope,
        "temperature slope",
        at,
    );
    assert_eq!(a.limited, b.limited, "limited {at}");
}

//==================================================================================================
// Function Name: hot_shortcut_equals_the_lookup_of_the_region
//   Description: Check that the shortcut above the dome matches the lookup of the region
//     Edit Date: Dec 28th, 2026.
//==================================================================================================
#[test]
fn hot_shortcut_equals_the_lookup_of_the_region() {
    for (fluid, p_low, p_high, t_low, t_high) in [
        ("Air", 1.0e5, 6.0e6, 250.0, 450.0),
        ("Nitrogen", 1.0e5, 6.0e6, 100.0, 450.0),
        ("CO2", 1.0e5, 2.0e7, 220.0, 450.0),
        ("Methane", 1.0e5, 1.0e7, 100.0, 450.0),
        ("Ethane", 1.0e5, 2.0e7, 220.0, 450.0),
        ("Hydrogen", 1.0e5, 1.0e7, 30.0, 450.0),
        ("Helium", 1.0e5, 1.0e6, 4.0, 450.0),
    ] {
        let mut state = AbstractState::new(fluid).unwrap();
        let mut hot = 0;
        for i in 0..=24 {
            for j in 0..=24 {
                let pressure = p_low + (p_high - p_low) * (i as f64) / 24.0;
                let t = t_low + (t_high - t_low) * (j as f64) / 24.0;
                if state
                    .set_state(Pair::PressureTemperature, pressure, t)
                    .is_err()
                {
                    continue;
                }
                let enthalpy = state.get_output(Output::Enthalpy).unwrap();
                let at = format!("{fluid} {pressure} {t}");
                for with_slope in [false, true] {
                    state.guess = None;
                    let by_region = state.get_flow_state_by_region(pressure, enthalpy, with_slope);
                    state.guess = None;
                    let shortcut = state.get_flow_state(pressure, enthalpy, with_slope);
                    assert!(by_region.is_ok(), "{at}");
                    assert_same_flow(by_region, shortcut, &at);
                }
                state.guess = None;
                let by_region = state.get_thermal_state_by_region(pressure, enthalpy);
                state.guess = None;
                let shortcut = state.get_thermal_state(pressure, enthalpy);
                assert!(by_region.is_ok(), "{at}");
                assert_same_thermal(by_region, shortcut, &at);

                // Count the States That Took the Shortcut------------------------------------------
                state.guess = None;
                if state.set_hot_state(pressure, enthalpy).is_some() {
                    hot += 1;
                }
            }
        }
        assert!(hot > 0, "{fluid} never took the shortcut");
    }
}

//==================================================================================================
// Function Name: newton_solution_matches_the_flash
//   Description: Check that Newton from a near or far last state matches the cold flash
//     Edit Date: Dec 28th, 2026.
//==================================================================================================
#[test]
fn newton_solution_matches_the_flash() {
    for (fluid, p_low, p_high, t_low, t_high) in [
        ("CO2", 1.0e5, 2.0e7, 220.0, 450.0),
        ("Nitrogen", 1.0e5, 6.0e6, 70.0, 450.0),
        ("Methane", 1.0e5, 1.0e7, 100.0, 450.0),
        ("Ethane", 1.0e5, 2.0e7, 220.0, 450.0),
        ("Hydrogen", 1.0e5, 1.0e7, 20.0, 450.0),
        ("Helium", 1.0e5, 1.0e6, 3.0, 450.0),
        ("Water", 1.0e5, 3.0e7, 280.0, 900.0),
        ("Air", 1.0e5, 2.0e7, 100.0, 450.0),
        ("R404A", 1.0e5, 1.0e7, 250.0, 450.0),
        ("R407C", 1.0e5, 1.0e7, 250.0, 450.0),
        ("R410A", 1.0e5, 1.0e7, 250.0, 450.0),
        ("R507A", 1.0e5, 1.0e7, 250.0, 450.0),
    ] {
        let mut warm = AbstractState::new(fluid).unwrap();
        let mut kept = warm.clone();
        let mut memories: Vec<StateMemory> = Vec::new();
        let mut cold = AbstractState::new(fluid).unwrap();
        let p_critical = cold.get_output(Output::CriticalPressure).unwrap();
        let t_critical = cold.get_output(Output::CriticalTemperature).unwrap();
        let mut solved = 0;
        for i in 0..=30 {
            let pressure = p_low + (p_high - p_low) * (i as f64) / 30.0;

            // Walk the Enthalpies of One Pressure Including the Dome and Its Lines-----------------
            let mut enthalpies = Vec::new();
            for j in 0..=40 {
                let t = t_low + (t_high - t_low) * (j as f64) / 40.0;
                if cold
                    .set_state(Pair::PressureTemperature, pressure, t)
                    .is_ok()
                {
                    enthalpies.push(cold.get_output(Output::Enthalpy).unwrap());
                }
            }
            if pressure < p_critical {
                for quality in [0.0, 0.5, 1.0] {
                    if cold
                        .set_state(Pair::PressureQuality, pressure, quality)
                        .is_ok()
                    {
                        enthalpies.push(cold.get_output(Output::Enthalpy).unwrap());
                    }
                }
            }
            enthalpies.sort_by(f64::total_cmp);

            // Append the Same Enthalpies in a Shuffled Order to Start Newton from Far Away---------
            let mut shuffled = enthalpies.clone();
            let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
            for k in (1..shuffled.len()).rev() {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                shuffled.swap(k, (x % (k as u64 + 1)) as usize);
            }
            enthalpies.extend(shuffled);

            memories.resize(enthalpies.len().max(memories.len()), StateMemory::default());
            for (&enthalpy, memory) in enthalpies.iter().zip(&mut memories) {
                // Compare the Flow and Thermal States with Those of the Cold Flash-----------------
                cold.guess = None;
                let flow_cold = cold.get_flow_state(pressure, enthalpy, true);
                cold.guess = None;
                let thermal_cold = cold.get_thermal_state(pressure, enthalpy);
                let flow_warm = warm.get_flow_state(pressure, enthalpy, true);
                let thermal_warm = warm.get_thermal_state(pressure, enthalpy);
                let at = format!("{fluid} {pressure} {enthalpy}");
                let has_slope = flow_warm.iter().all(|flow| flow.density_slope.is_some());
                assert!(has_slope, "no slope {at}");
                assert_same_flow(flow_cold.clone(), flow_warm, &at);
                assert_same_thermal(thermal_cold.clone(), thermal_warm, &at);

                // Compare the Calls from a Memory That Holds an Older Pressure and Then This One---
                for _ in 0..2 {
                    let flow = kept.get_flow_state_with(memory, pressure, enthalpy, true);
                    let thermal = kept.get_thermal_state_with(memory, pressure, enthalpy);
                    assert_same_flow(flow_cold.clone(), flow, &at);
                    assert_same_thermal(thermal_cold.clone(), thermal, &at);
                }

                // Count the States the Newton Solution Took----------------------------------------
                let guess = warm.guess;
                if guess.is_some() && warm.set_guessed_state(enthalpy, pressure) {
                    solved += 1;

                    // Check That a Glide Takes Newton Only Where It Is Hotter Than the Dome--------
                    let (t, _) = warm.guess.unwrap();
                    assert!(
                        warm.glide != Some(true) || t > GLIDE_HOT_RATIO * t_critical,
                        "cold {at}"
                    );
                }
            }
        }
        assert!(solved > 0, "{fluid} never took the Newton solution");
    }
}
