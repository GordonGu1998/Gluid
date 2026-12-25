//==================================================================================================
// Stress the Functions of state.cpp from Many Threads under a Sanitizer
//==================================================================================================
// Import Components from the Standard Library======================================================
#include <atomic>
#include <cstdio>
#include <cstring>
#include <string>
#include <thread>
#include <vector>

// Import the Parts of CoolProp That Name the Keys==================================================
#include "AbstractState.h"
#include "CoolPropLib.h"
#include "DataStructures.h"

//==================================================================================================
// Interface under Test
//==================================================================================================
// Declare the Batch as state.cpp Lays It Out=======================================================
struct Batch {
    long pair;
    double inputs[2];
    long keys[5];
    double values[5];
};

extern "C" {
void* gluid_state_new(const char*, const char*, long*, char*, long);
void gluid_state_free(void*);
void gluid_state_update(void*, long, double, double, long*, char*, long);
void gluid_state_update_and_5_out(void*, Batch*, long*, char*, long);
void gluid_state_specify_phase(void*, const char*, long*, char*, long);
void gluid_state_unspecify_phase(void*, long*, char*, long);
double gluid_state_keyed_output(void*, long, long*, char*, long);
double gluid_state_first_partial_deriv(void*, long, long, long, long*, char*, long);
double gluid_state_first_two_phase_deriv(void*, long, long, long, long*, char*, long);
}

//==================================================================================================
// Constants
//==================================================================================================
// Define the Fluids, the Threads and the Points of Each Grid Side==================================
static const char* FLUIDS[] = {"CarbonDioxide", "Nitrogen", "Methane", "Air",
                               "Hydrogen",      "Helium",   "Water"};
static const int FLUID_COUNT = 7;
static const int THREADS = 11;
static const int SIDE = 6;
static const long LENGTH = 500;

//==================================================================================================
// Record
//==================================================================================================
// Keep Every Value and Message of One Sweep as Text================================================
struct Log {
    std::string text;
    long code = 0;
    char message[LENGTH] = {};

    void add(double value) {
        char number[64];
        std::snprintf(number, sizeof number, "%a,%ld;", code ? 0.0 : value, code);
        text += number;
        if (code == 1) {
            text += message;
        }
    }
};

//==================================================================================================
// Function Name: make
//   Description: Create a state of a fluid and record the outcome
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
static void* make(const char* fluid, Log& log) {
    void* state = gluid_state_new("HEOS", fluid, &log.code, log.message, LENGTH);
    log.add(state != nullptr);
    return state;
}

//==================================================================================================
// Function Name: add_batch
//   Description: Run one update with five outputs and record the values
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
static void add_batch(void* state, double density, double temperature, Log& log) {
    using namespace CoolProp;
    Batch batch = {DmassT_INPUTS,
                   {density, temperature},
                   {iP, iHmass, iCvmass, iisothermal_compressibility, iPhase},
                   {-1, -1, -1, -1, -1}};
    gluid_state_update_and_5_out(state, &batch, &log.code, log.message, LENGTH);
    for (double value : batch.values) {
        log.add(value);
    }
}

//==================================================================================================
// Function Name: sweep
//   Description: Make every kind of call on one state over a grid and record the results
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
static void sweep(void* state, Log& log) {
    using namespace CoolProp;
    long* code = &log.code;
    char* message = log.message;
    auto read = [&](parameters key) {
        const double value = gluid_state_keyed_output(state, key, code, message, LENGTH);
        log.add(value);
        return value;
    };
    auto update = [&](input_pairs pair, double value1, double value2) {
        gluid_state_update(state, pair, value1, value2, code, message, LENGTH);
        log.add(0);
    };
    const double p_critical = read(iP_critical);
    const double t_critical = read(iT_critical);
    const double t_min = read(iT_min);
    for (int i = 0; i < SIDE; ++i) {
        for (int j = 0; j < SIDE; ++j) {
            const double p = p_critical * (0.05 + 2.4 * i / (SIDE - 1));
            const double t = t_min + 2.0 + (1.8 * t_critical - t_min) * j / (SIDE - 1);
            update(PT_INPUTS, p, t);
            const double h = read(iHmass);
            const double density = read(iDmass);
            read(iviscosity);
            read(iconductivity);
            read(iPrandtl);
            read(iisobaric_expansion_coefficient);
            log.add(gluid_state_first_partial_deriv(state, iDmass, iP, iHmass, code, message,
                                                    LENGTH));
            update(HmassP_INPUTS, h, p);

            // Impose the Gas Phase and Release It Again============================================
            gluid_state_specify_phase(state, "phase_gas", code, message, LENGTH);
            add_batch(state, density, t, log);
            gluid_state_unspecify_phase(state, code, message, LENGTH);
            add_batch(state, density, t, log);

            // Solve the Saturated and Two Phase States=============================================
            if (p < p_critical) {
                update(PQ_INPUTS, p, 0.5);
                const double t_saturation = read(iT);
                log.add(gluid_state_first_two_phase_deriv(state, iDmass, iP, iHmass, code, message,
                                                          LENGTH));
                update(QT_INPUTS, 1.0, t_saturation);
            }

            // Make Refused Calls So That Exceptions Unwind on Many Threads=========================
            update(HmassP_INPUTS, 1e12, p);
            gluid_state_specify_phase(state, "no_such_phase", code, message, LENGTH);
            log.add(0);
        }
    }
}

//==================================================================================================
// Function Name: build_tables
//   Description: Repeat the setup Gluid runs before its first state
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
static void build_tables() {
    Log log;
    get_param_index("pcrit");
    get_input_pair_index("PT_INPUTS");
    void* state = make("Nitrogen", log);
    gluid_state_keyed_output(state, get_param_index("pcrit"), &log.code, log.message, LENGTH);
    gluid_state_specify_phase(state, "phase_gas", &log.code, log.message, LENGTH);
    gluid_state_free(state);
}

//==================================================================================================
// Function Name: stress
//   Description: Compare sweeps on many threads with a sweep on one thread
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
static int stress() {
    build_tables();
    int bad = 0;

    // Give Each Thread Its Own Fluid First and Then Put All Threads on One Fluid===================
    for (int mode = -1; mode < FLUID_COUNT; ++mode) {
        std::vector<Log> results(THREADS), born(THREADS);
        std::vector<void*> handed(THREADS, nullptr);

        // Make Half of the States Here to Use and Free Them on the Workers=========================
        for (int k = 1; mode >= 0 && k < THREADS; k += 2) {
            handed[k] = make(FLUIDS[mode], born[k]);
        }
        std::atomic<int> ready{0};
        std::vector<std::thread> pool;
        for (int k = 0; k < THREADS; ++k) {
            pool.emplace_back([&, k] {
                ready.fetch_add(1);
                while (ready.load() < THREADS) {
                    std::this_thread::yield();
                }
                const char* fluid = FLUIDS[mode < 0 ? k % FLUID_COUNT : mode];
                void* state = handed[k] ? handed[k] : make(fluid, born[k]);
                sweep(state, results[k]);
                gluid_state_free(state);
                Log refused;
                make("NoSuchFluid", refused);
            });
        }
        for (auto& thread : pool) {
            thread.join();
        }
        for (int k = 0; k < (mode < 0 ? FLUID_COUNT : 1); ++k) {
            Log reference, serial;
            void* state = make(FLUIDS[mode < 0 ? k : mode], reference);
            sweep(state, serial);
            gluid_state_free(state);
            for (int j = 0; j < THREADS; ++j) {
                if (mode >= 0 || j % FLUID_COUNT == k) {
                    bad += results[j].text != serial.text;
                }
            }
        }
    }
    std::printf("threads differing from the serial sweep: %d\n", bad);
    return bad != 0;
}

//==================================================================================================
// Function Name: race
//   Description: Race on purpose to show that the thread sanitizer reports a race
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
static int raced = 0;
static int race() {
    auto add = [] {
        for (int i = 0; i < 100000; ++i) {
            raced += 1;
        }
    };
    std::thread first(add);
    std::thread second(add);
    first.join();
    second.join();
    return 0;
}

//==================================================================================================
// Main
//==================================================================================================
int main(int argc, char** argv) {
    return argc > 1 && std::strcmp(argv[1], "race") == 0 ? race() : stress();
}
