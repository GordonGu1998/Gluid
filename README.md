# Gluid

[![CI](https://github.com/GordonGu1998/Gluid/actions/workflows/ci.yml/badge.svg)](https://github.com/GordonGu1998/Gluid/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](https://github.com/GordonGu1998/Gluid/blob/main/LICENSE)

**Fluid properties for Rust, built by `cargo build` alone.**

Gluid gives Rust programs the thermophysical properties of more than 130 pure and pseudo-pure fluids
(density, heat capacity, saturation, critical and triple points, and viscosity and conductivity for
about half of them) from [CoolProp](https://coolprop.org), the open-source equation-of-state
library. CoolProp is compiled from vendored source inside your normal build and linked into your
executable. There is no CMake, no Python, no download at build time, and no dynamic library to ship
or to find at run time.

## Features

- **One command.** `cargo build` compiles CoolProp 8.0.0 together with the rest of your crates.
  The only tool needed is a C++17 compiler, which Rust needs on every platform anyway.
- **One file.** CoolProp is linked statically, so the executable runs without a `.dylib`, `.so` or
  `.dll` next to it and without a library path baked in.
- **Reference-quality data.** Helmholtz equations of state (backend `HEOS`) for fluids such as
  nitrogen, carbon dioxide, methane, hydrogen, helium, water and air, addressed by CoolProp's names.
- **Four input pairs, fifteen outputs**, all in SI units: pressure and temperature, enthalpy and
  pressure, pressure and quality, quality and temperature. Quality gives the saturation line and the
  two-phase region. The Prandtl number is an output (new in 0.2.0).
- **First partial derivatives (new in 0.2.0).** Any derivative among density, enthalpy, pressure and
  temperature of a single-phase state, for example the density against the pressure at constant
  enthalpy. A two-phase state, where CoolProp returns a wrong value, is refused.
- **Flow and thermal states (new in 0.3.0).** Density, viscosity and the density slope at constant
  enthalpy, and conductivity, specific heat and temperature, at a pressure and an enthalpy, in the
  single-phase and the two-phase region. The two-phase state is the homogeneous mixture of the
  saturated liquid and vapor. The slope is CoolProp's two-phase derivative (Thorade and Saadat,
  2013), which assumes a pure fluid; for a fluid with a temperature glide (air) or below the
  lowest temperature of the equation of state it follows from central differences of the
  saturated properties. Across the dome of air the temperature runs from the bubble to the dew
  point. An enthalpy outside the range of the equation of state is moved inside and flagged.
- **Starting values for repeated calls (new in 0.3.5).** A `StateMemory` keeps the last solution
  and the saturated properties of a series of nearby states, so a program that alternates between
  several series starts each call from the right one.
- **Phase data (new in 0.3.0).** Critical and triple points, melting line, the sublimation line of
  carbon dioxide, a saturation-line test, and tables of the phase boundaries that classify a state
  as liquid, gas, two-phase or supercritical.
- **Thread safe.** Each state is owned by one thread, any number of states run in parallel, and the
  results are bit-identical to a single-threaded run.
- **Honest errors.** A failed call returns CoolProp's own message as a `String`; an output that is
  not a finite number is refused.
- **Checked against CMake.** On a grid of 2026 states of six fluids and in a full seal-simulation
  workload, every result is bit-identical to a CoolProp 8.0.0 built with CMake from the same commit.

## Gluid and rfluids

[rfluids](https://github.com/portyanikhin/rfluids) is the other CoolProp crate for Rust. It is
broader: it covers mixtures, humid air and incompressible fluids. Gluid is narrower on purpose, and
it differs in how CoolProp reaches your program and in what is checked:

| | Gluid | rfluids 0.6 |
|---|---|---|
| CoolProp comes as | vendored source, compiled by `cargo build` | prebuilt dynamic libraries |
| Linking | static, one executable | dynamic, the library is copied next to the build |
| To build | a C++17 compiler | nothing extra (libclang only to regenerate bindings) |
| To ship | the executable | the executable and the CoolProp library |
| Source of the numbers | pinned CoolProp commit in the repository | binaries as shipped |
| Checked against | a CMake build of the same commit, bit for bit | not stated |
| Threads | `Send` states, documented locks, parallel equals serial | `Send`, not `Sync`, no guarantee stated |
| Partial derivatives | `get_derivative(of, wrt, constant)` | no general method on `Fluid` |

What Gluid adds beyond the table:

- **No CoolProp library to lose at run time.** The executable needs no CoolProp `.dylib`, `.so` or
  `.dll` next to it and holds no library path of the build machine.
- **You can read what runs.** The 66 C++ files and the fluid data are in the repository, and the
  build is the same on macOS, Windows (MSVC) and Linux.
- **Derivatives without finite differences.** The density against the pressure at constant
  enthalpy costs about 0.1 microseconds and agrees with its thermodynamic identity to a few ulps.
- **A stable surface.** `Pair`, `Output` and `Variable` are `#[non_exhaustive]`, versions follow
  Cargo's SemVer reading, and the minimum Rust version is 1.85.

Choose rfluids instead if you need mixtures, humid air, incompressible fluids, the IF97 backend,
entropy or the speed of sound today, or a Windows or Linux build on ARM, which Gluid has not tested
yet. The table reflects the public documentation of rfluids 0.6.0.

## Installation

Add Gluid to `Cargo.toml`:

```toml
[dependencies]
gluid = { git = "https://github.com/GordonGu1998/Gluid", tag = "v0.3.5" }
```

The first build compiles about 66 C++ files: roughly 30 seconds on 11 cores and a few minutes on
one core. Later builds reuse the result.

| Platform | Needs |
|---|---|
| macOS | Xcode command line tools (`xcode-select --install`) |
| Windows | Visual Studio Build Tools with the C++ workload (the MSVC toolchain of Rust) |
| Linux | `g++` or `clang++` with the C++ standard library |

## Quick start

```rust
use gluid::{AbstractState, Output, Pair};

// Create the state of a pure fluid by the name CoolProp knows it by.
let mut nitrogen = AbstractState::new("Nitrogen").unwrap();

// Update it from two inputs in the order of the pair: pressure in Pa, temperature in K.
nitrogen.set_state(Pair::PressureTemperature, 2.0e6, 300.0).unwrap();

// Read any output of that state.
let density = nitrogen.get_output(Output::Density).unwrap();
let conductivity = nitrogen.get_output(Output::Conductivity).unwrap();
assert!((density - 22.52341).abs() < 1e-4); // kg/m3
assert!((conductivity - 0.02670885).abs() < 1e-7); // W/m/K
```

Saturation and two-phase states use the quality (0 for saturated liquid, 1 for saturated vapor):

```rust
use gluid::{AbstractState, Output, Pair};

let mut co2 = AbstractState::new("CO2").unwrap();
co2.set_state(Pair::PressureQuality, 5.0e6, 0.0).unwrap();
let saturation_temperature = co2.get_output(Output::Temperature).unwrap();
assert!((saturation_temperature - 287.4339).abs() < 1e-3); // K
```

An unknown fluid or an impossible state is an `Err` holding the message of CoolProp:

```rust
use gluid::AbstractState;

assert!(AbstractState::new("NoSuchFluid").is_err());
```

A state is cloned by replaying its last update, which gives every thread its own copy:

```rust
use gluid::{AbstractState, Output, Pair};
use std::thread;

let mut state = AbstractState::new("Methane").unwrap();
state.set_state(Pair::PressureTemperature, 1.0e6, 300.0).unwrap();
let handles: Vec<_> = (0..4)
    .map(|_| {
        let mut copy = state.clone();
        thread::spawn(move || copy.get_output(Output::Density).unwrap())
    })
    .collect();
for handle in handles {
    assert!(handle.join().unwrap() > 0.0);
}
```

A partial derivative names the variable it is of, with respect to, and at constant. It is refused
for a two-phase state, where CoolProp has no single-phase derivative:

```rust
use gluid::{AbstractState, Pair, Variable};

let mut nitrogen = AbstractState::new("Nitrogen").unwrap();
nitrogen.set_state(Pair::PressureTemperature, 2.0e6, 300.0).unwrap();

// Density against pressure at constant enthalpy, in s2/m2.
let slope = nitrogen
    .get_derivative(Variable::Density, Variable::Pressure, Variable::Enthalpy)
    .unwrap();
assert!(slope > 0.0);
```

The flow and thermal states (new in 0.3.0) take a pressure and a static enthalpy and choose the
region themselves. A single-phase state is solved by Newton steps from the last single-phase state
of the same `AbstractState`, so calls along a smooth field (one state per thread) are several times
faster than a fresh flash. They agree with it within a relative 1e-7, slightly less closely next to
the critical point. A fluid with a temperature glide (air and the refrigerant blends) is solved this
way only above 1.1 times its critical temperature and keeps the flash below. A state between the
saturated enthalpies is the homogeneous two-phase mixture:

```rust
use gluid::{AbstractState, Pair};

let mut water = AbstractState::new("Water").unwrap();
water.set_state(Pair::PressureQuality, 2.0e5, 0.3).unwrap();
let enthalpy = water.get_output(gluid::Output::Enthalpy).unwrap();

// Density, viscosity and the density slope at constant enthalpy, in SI units.
let flow = water.get_flow_state(2.0e5, enthalpy, true).unwrap();
assert!(flow.density_slope.unwrap() > 0.0);

// Conductivity, specific heat, temperature and the temperature slope.
let thermal = water.get_thermal_state(2.0e5, enthalpy).unwrap();
assert_eq!(thermal.temperature_slope, 0.0);
```

A program that alternates between states far apart keeps one `StateMemory` (new in 0.3.5) for each
series of nearby states. Each call then starts from the last solution of its own series, and a
thermal state at an unchanged pressure reads the saturated properties back instead of flashing them
again. The results agree with the plain calls within the tolerance of the iteration. A memory serves
one fluid only:

```rust
use gluid::{AbstractState, StateMemory};

let mut nitrogen = AbstractState::new("Nitrogen").unwrap();

// Follow a cold and a hot series of states with one memory each.
let mut memories = [StateMemory::default(); 2];
for step in 0..5 {
    let pressure = 2.0e6 + 1.0e4 * f64::from(step);
    for (memory, enthalpy) in memories.iter_mut().zip([3.0e5, 6.0e5]) {
        let flow = nitrogen.get_flow_state_with(memory, pressure, enthalpy, false).unwrap();
        let thermal = nitrogen.get_thermal_state_with(memory, pressure, enthalpy).unwrap();
        assert!(flow.density > 0.0 && thermal.temperature > 0.0);
    }
}
```

The saturation lines belong to the two-phase region. All these calls change the current state of the
`AbstractState`. A failed update of any kind leaves the state as a new one, because CoolProp
refuses every later update of a state whose flash failed.

Run `cargo run --example properties` to print every feature: the outputs including the Prandtl
number, saturation, the enthalpy flash, partial derivatives checked against their identity, fixed
points, error messages, copies on four threads and the fluid JSON.

## API overview

| Item | Purpose |
|---|---|
| `AbstractState::new(fluid)` | Create the state of a pure fluid (backend `HEOS`) |
| `AbstractState::set_state(pair, a, b)` | Update from two inputs in the order of the pair |
| `AbstractState::get_output(output)` | Read an output of the current state |
| `AbstractState::get_derivative(of, wrt, constant)` | First partial derivative, single phase |
| `AbstractState::get_flow_state(p, h, with_slope)` | Density, viscosity and density slope, any region |
| `AbstractState::get_thermal_state(p, h)` | Conductivity, specific heat and temperature, any region |
| `AbstractState::get_flow_state_with(memory, p, h, with_slope)` | The flow state, started from a `StateMemory` |
| `AbstractState::get_thermal_state_with(memory, p, h)` | The thermal state, started from a `StateMemory` |
| `AbstractState::get_phase_data()` | Critical and triple points, melting and sublimation lines |
| `AbstractState::get_phase_boundary((p_low, p_high))` | Phase tables; `PhaseBoundary::get_phase(p, h)` |
| `AbstractState::is_on_saturation_line(p, t)` | Whether a pressure and a temperature are saturated |
| `AbstractState::clone()` | New state with the same last update |
| `get_fluid_json(fluid)` | JSON description of a fluid (`None` if unknown) |
| `COOLPROP_VERSION` | Version of the linked CoolProp (`"8.0.0"`) |

| `Pair` | Inputs, in this order |
|---|---|
| `PressureTemperature` | pressure in Pa, temperature in K |
| `EnthalpyPressure` | specific enthalpy in J/kg, pressure in Pa |
| `PressureQuality` | pressure in Pa, quality 0 to 1 |
| `QualityTemperature` | quality 0 to 1, temperature in K |

| `Output` | Unit |
|---|---|
| `Density` | kg/m3 |
| `Enthalpy` | J/kg |
| `SpecificHeat` (at constant pressure) | J/kg/K |
| `Viscosity` | Pa s |
| `Conductivity` | W/m/K |
| `Temperature`, `CriticalTemperature`, `MinTemperature`, `TripleTemperature` | K |
| `Pressure`, `CriticalPressure`, `TriplePressure` | Pa |
| `IsothermalCompressibility` | 1/Pa |
| `IsobaricExpansion` | 1/K |
| `Prandtl` | none |

| `Variable` | Unit |
|---|---|
| `Density` | kg/m3 |
| `Enthalpy` | J/kg |
| `Pressure` | Pa |
| `Temperature` | K |

`Pair`, `Output` and `Variable` are `#[non_exhaustive]`: a later version can add entries without a
breaking change, so a `match` on them needs a wildcard arm.

An output that was an input of the last update is returned exactly as it was given.

## Platform status

| Platform | Status |
|---|---|
| macOS arm64 | tested |
| macOS x86_64 | tested (Rosetta 2) |
| Windows x64 (MSVC) | tested by CI |
| Linux x64 (GCC) | tested by CI |
| Windows and Linux on ARM | not tested yet |

## Limitations

- Pure and pseudo-pure fluids with the backend `HEOS` only: no mixtures, no humid air, no
  incompressible liquids, no tabular backends, and no REFPROP (its library is proprietary).
- CoolProp has no viscosity model for 71 of its 136 fluids and no conductivity model for 74. Reading
  such an output, or a flow or thermal state that needs it, returns CoolProp's message as an error.
- Four input pairs and the fifteen outputs above. Partial derivatives are first order, among the
  four variables above, and for single-phase states only.
- SI units as plain `f64`; there are no unit types.

## Build environment

| Variable | Effect |
|---|---|
| `GLUID_CHECK_ONLY=1` | Skip the C++ build, for `cargo check` and `cargo clippy` of a target this machine cannot compile for. Nothing links. `DOCS_RS` does the same. |
| `MACOSX_DEPLOYMENT_TARGET` | Lowest macOS the objects run on (`.cargo/config.toml` of this repository sets 12.0). |
| `CXX`, `CXXFLAGS` | Compiler and flags, as for every crate that uses the `cc` crate. |

On Windows, `-C target-feature=+crt-static` selects the static C runtime for CoolProp as well.

## Updating CoolProp

`vendor/` and `data/` come from a pinned CoolProp commit through `tools/vendor.py`. The tool lets
CoolProp's own CMake write the compile database and the generated data, copies the files the
compiler reads, and records the release in `vendor/SOURCE`. CMake and Python 3 are needed for that
tool only. Change `TAG` and `COMMIT` in the script, run it, then run `cargo test`.

## Contributing

Issues and pull requests are welcome. Before a pull request run:

```text
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests are a package of their own, [gluid-tests](gluid-tests/README.md), which is never
published. After a change to the C++ side also run `python3 gluid-tests/sanitize/run.py`.

New code follows the layout of the existing files: section dividers, a header for every function,
one imperative sentence per comment, and lines of at most 100 characters.

## License

Gluid is licensed under the [MIT License](https://github.com/GordonGu1998/Gluid/blob/main/LICENSE). The sources in `vendor/` and the data in
`data/` are not modified and keep the licenses of their projects (CoolProp MIT, Eigen MPL-2.0,
Boost and msgpack-c BSL-1.0, valijson BSD-2-Clause, incbin Unlicense, and others); see
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Acknowledgements

Gluid is built on [CoolProp](https://coolprop.org) by Ian H. Bell and the CoolProp developers and is
not affiliated with the CoolProp project. If you publish results obtained with it, please cite:

> I. H. Bell, J. Wronski, S. Quoilin, V. Lemort, "Pure and Pseudo-pure Fluid Thermophysical Property
> Evaluation and the Open-Source Thermophysical Property Library CoolProp", *Industrial &
> Engineering Chemistry Research* 53 (2014) 2498-2508, <https://doi.org/10.1021/ie4033999>
