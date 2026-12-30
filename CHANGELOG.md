# Changelog

## Unreleased

- Add `StateMemory` with `AbstractState::get_flow_state_with` and
  `AbstractState::get_thermal_state_with`, for programs that evaluate nearby states again and
  again. Each call starts the equation of state from the temperature and density in the memory, and
  a thermal state at an unchanged pressure reads the saturated properties back instead of flashing
  them again. The results agree with the plain calls within the tolerance of the iteration.
- `get_thermal_state` flashes three times in place of four inside the two-phase region. Its results
  do not change.

## 0.3.4

- `get_flow_state` and `get_thermal_state` now also solve a fluid with a temperature glide by Newton
  steps, when both the last state and the solution are hotter than 1.1 times its critical
  temperature, where no dome exists. These are air and the refrigerant blends R404A, R407C, R410A
  and R507A. Colder states keep the flash of CoolProp. A flow state of air takes about 6 in place
  of 43 microseconds of processor time on 11 threads.
- `get_thermal_state` skips the saturation lookup of a state hotter than the dome, as
  `get_flow_state` did already, and both save a flash next to a colder state. One pair of calls
  along a smooth field on one thread, in microseconds and before: air at 2 MPa 4.1 (16.9), nitrogen
  at 2 MPa 4.7 (7.7), carbon dioxide at 6 MPa from liquid to gas 14.4 (19.2), at 14 MPa unchanged.
- Results still agree with the flash within a relative 1e-7 (1.4e-7 next to the critical point of
  one fluid) but can differ from those of 0.3.3 in the last digits.
- Fix a panic when a state solved exactly at the critical pressure is cloned. The flash of CoolProp
  fails there, so the clone is now solved from the temperature and density of the original.
- The documentation now says when `PhaseBoundary::get_phase` panics and that CoolProp has viscosity
  and conductivity models for about half of its fluids only.

## 0.3.3

- Property calls on many threads are no longer held back by shared locks. Each state now holds its
  CoolProp object and calls it directly (`src/state.cpp`), in place of the handle table of
  CoolProp's C interface and its single mutex. Gluid's own lock keeps one slot per thread, so
  threads no longer write one shared counter; a lookup of global data takes every slot and still
  cannot overlap a call on a state. Results do not change and the public items are the same.
- One `get_flow_state` plus one `get_thermal_state` per enthalpy, shared over 11 threads of an
  11-core Mac, in thousands of pairs per second (before: at 11 threads, and at the best thread
  count): carbon dioxide at 14 MPa 1040 (200, 620), at 6 MPa across the dome 350 (108, 235),
  nitrogen at 2 MPa 785 (112, 415). Air stays at 70, its time goes into the flash itself.
- Build with Rust 1.85 again. Since 0.3.0 one `if let` chain needed Rust 1.88.
- The tests are a package of their own, `gluid-tests`, outside the published crate. `cargo test`
  at the root still runs them.
- Fix a crash in programs that create their first states, or solve their first states by Newton
  steps, on several threads at once. CoolProp 8.0.0 builds some of its global tables (phase names,
  backends, settings) when they are first used, without any guard, so two threads could build the
  same table at the same time. Gluid now builds them once, on one thread and under its exclusive
  lock, before it creates the first state. Results do not change.

## 0.3.2

- `get_flow_state` and `get_thermal_state` solve a single-phase state of a pure fluid by Newton
  steps in temperature and density, started from the last single-phase state of the same
  `AbstractState`. Each step is one density-temperature update that also returns the pressure,
  the enthalpy, `c_v`, the isothermal compressibility and the isobaric expansion coefficient, from
  which the Jacobian follows exactly. A step that fails, leaves the range of the equation of state
  or ends in a state that is not stable, or a root below the critical temperature that the phase
  test of CoolProp puts inside the dome, falls back to the flash of CoolProp, as does every fluid
  with a temperature glide (air).
- A call at the pressure and enthalpy of the last update keeps the current state, and the critical
  point and the range of the equation of state are read once per state, so a `get_thermal_state`
  after a `get_flow_state` at the same point costs only its property reads (also for air).
- One `get_flow_state` plus one `get_thermal_state` call, walking 20 000 enthalpies in order (in a
  shuffled order): carbon dioxide at 14 MPa 215 to 6.0 (10.5) microseconds, at 6 MPa across the
  dome 76 to 16.8 (28.6), nitrogen at 2 MPa 49.7 to 10.5 (19.6), water at 1 MPa 56.5 to 26.7
  (35.1), hydrogen at 1 MPa 39.5 to 4.8 (10.7), air 68.4 to 64.5 with identical results.
- Results agree with the flash to round-off: within a relative 1e-9 away from the critical point
  and 1e-7 next to it, where the flash itself is about as far from the inverse of a `(P, T)`
  state. A result now depends on the previous call by that round-off, so a run repeats exactly,
  but another order of the calls (another split over threads) can differ in the last digits.
- `set_state` and every other public item are unchanged.

## 0.3.1

- `get_flow_state` flashes the enthalpy and the pressure first and skips the saturation lookup when
  the temperature lies above the critical temperature (1.1 times that for a fluid with a glide).
  The returned bits do not change; air at 300 K between 1 and 20 bar takes 20 instead of 32
  microseconds per call. A state below that temperature takes the unchanged path.

## 0.3.0

- Breaking: removed `AbstractState::get_two_phase_density_derivative` (0.2.1).
- Breaking: `set_state` replaces the state after a failed update with a new one (no last update),
  because CoolProp refuses every later update of a state whose flash failed.
- Added `get_flow_state(pressure, enthalpy, with_slope)` and `get_thermal_state(pressure,
  enthalpy)` with `FlowState` and `ThermalState`: density, viscosity, density slope at constant
  enthalpy, conductivity, specific heat, temperature and its slope in the single-phase and the
  homogeneous two-phase region (mixture rules of Arauz and San Andres, 1998). The saturation lines
  belong to the two-phase region. An enthalpy that the equation of state refuses at the edge of
  its range is moved just inside it and `limited` is set.
- The two-phase density slope is CoolProp's two-phase derivative (Thorade and Saadat, 2013, pure
  fluids) only for a fluid without a temperature glide and at or above the lowest temperature of
  the equation of state. Otherwise (air; carbon dioxide and helium below the triple point, where
  the derivative drifts by up to 30 per cent) it follows from central differences of the saturated
  properties. Across the dome of air the temperature runs linearly in the quality from the bubble
  to the dew point.
- Added `get_phase_data`, `PhaseData`, `MeltingLine`, `MeltingLineKind`, `SublimationLine`,
  `get_phase_boundary`, `PhaseBoundary`, `Phase` and `is_on_saturation_line`. For air the phase
  tables avoid the critical region between the maxcondentherm and the maxcondenbar (Lemmon et al.,
  2000), where the flash fails.
- New dependency `serde_json` (fluid data).

## 0.2.1

- Added `AbstractState::get_two_phase_density_derivative()` (removed in 0.3.0).

## 0.2.0

- Breaking: `Pair` and `Output` are `#[non_exhaustive]`; a `match` on them needs a wildcard arm.
- Added `AbstractState::get_derivative(of, wrt, constant)` and the enum `Variable` (density,
  enthalpy, pressure, temperature): first partial derivatives of a single-phase state. A two-phase
  state and a repeated variable are refused.
- Added `Output::Prandtl`, the Prandtl number.
- The example prints every feature; the README compares Gluid with rfluids; `examples` joins the
  packaged files.

## 0.1.0

First release. CoolProp 8.0.0 (commit `ae81610e7d23efc57f9d051c8e70a4d66e87537f`) compiled from
vendored source by `build.rs` and linked statically. `AbstractState`, `Pair`, `Output`,
`get_fluid_json` and `COOLPROP_VERSION`.
