//==================================================================================================
// Direct Calls on One State
//==================================================================================================
// Replace the Handle Table of the C Interface with Direct Calls on One State=======================
// Report Errors with the Codes and Messages of the Same Functions in the C Interface===============

//==================================================================================================
// Import
//==================================================================================================
#include <cstring>
#include <string>

#include "AbstractState.h"
#include "CoolProp/Exceptions.h"
#include "CoolProp/FPUGuard.h"
#include "DataStructures.h"

namespace {

// Declare the Inputs and Results of One Update with Five Outputs===================================
struct Batch {
    long pair;
    double inputs[2];
    long keys[5];
    double values[5];
};

//==================================================================================================
// Function Name: report
//   Description: Turn the exception in flight into the error code and message of the C interface
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
void report(long* errcode, char* message, long length) noexcept {
    try {
        try {
            throw;
        } catch (CoolProp::CoolPropBaseError& error) {
            const std::string text = std::string("Error: ") + error.what();
            if (text.size() < static_cast<std::size_t>(length)) {
                *errcode = 1;
                std::memcpy(message, text.c_str(), text.size() + 1);
            } else {
                *errcode = 2;
            }
        }
    } catch (...) {
        *errcode = 3;
    }
}

//==================================================================================================
// Function Name: call
//   Description: Run one call with the floating point guard and let no exception leave it
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
template <class Body>
void call(long* errcode, char* message, long length, Body body) noexcept {
    *errcode = 0;
    CoolProp::fpu_guard guard;
    try {
        body();
    } catch (...) {
        report(errcode, message, length);
    }
}

//==================================================================================================
// Function Name: get_state
//   Description: Read the pointer of the caller as a state of the library
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
CoolProp::AbstractState& get_state(void* state) {
    return *static_cast<CoolProp::AbstractState*>(state);
}

//==================================================================================================
// Function Name: get_parameter
//   Description: Read the key of the caller as a parameter of the library
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
CoolProp::parameters get_parameter(long key) {
    return static_cast<CoolProp::parameters>(key);
}

}  // namespace

//==================================================================================================
// State
//==================================================================================================
//==================================================================================================
// Function Name: gluid_state_new
//   Description: Create a state that the caller owns and return no state on failure
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
extern "C" void* gluid_state_new(const char* backend, const char* fluid, long* errcode,
                                 char* message, long length) {
    void* state = nullptr;
    call(errcode, message, length,
         [&] { state = CoolProp::AbstractState::factory(backend, fluid); });
    return state;
}

//==================================================================================================
// Function Name: gluid_state_free
//   Description: Free a state that the caller does not use again
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
extern "C" void gluid_state_free(void* state) {
    CoolProp::fpu_guard guard;
    try {
        delete static_cast<CoolProp::AbstractState*>(state);
    } catch (...) {
    }
}

//==================================================================================================
// Update
//==================================================================================================
//==================================================================================================
// Function Name: gluid_state_update
//   Description: Update a state from two inputs
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
extern "C" void gluid_state_update(void* state, long pair, double value1, double value2,
                                   long* errcode, char* message, long length) {
    call(errcode, message, length, [&] {
        get_state(state).update(static_cast<CoolProp::input_pairs>(pair), value1, value2);
    });
}

//==================================================================================================
// Function Name: gluid_state_update_and_5_out
//   Description: Update a state and read five outputs without a report of a failed step
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
extern "C" void gluid_state_update_and_5_out(void* state, Batch* batch, long* errcode,
                                             char* message, long length) {
    call(errcode, message, length, [&] {
        CoolProp::AbstractState& fluid = get_state(state);
        try {
            fluid.update(static_cast<CoolProp::input_pairs>(batch->pair), batch->inputs[0],
                         batch->inputs[1]);
            for (int i = 0; i < 5; ++i) {
                batch->values[i] = fluid.keyed_output(get_parameter(batch->keys[i]));
            }
        } catch (...) {
        }
    });
}

//==================================================================================================
// Function Name: gluid_state_specify_phase
//   Description: Impose a phase by its name on later updates
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
extern "C" void gluid_state_specify_phase(void* state, const char* phase, long* errcode,
                                          char* message, long length) {
    call(errcode, message, length, [&] {
        get_state(state).specify_phase(CoolProp::get_phase_index(std::string(phase)));
    });
}

//==================================================================================================
// Function Name: gluid_state_unspecify_phase
//   Description: Release the imposed phase
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
extern "C" void gluid_state_unspecify_phase(void* state, long* errcode, char* message,
                                            long length) {
    call(errcode, message, length, [&] { get_state(state).unspecify_phase(); });
}

//==================================================================================================
// Output
//==================================================================================================
//==================================================================================================
// Function Name: gluid_state_keyed_output
//   Description: Read one output of a state by its key
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
extern "C" double gluid_state_keyed_output(void* state, long key, long* errcode, char* message,
                                           long length) {
    double value = _HUGE;
    call(errcode, message, length,
         [&] { value = get_state(state).keyed_output(get_parameter(key)); });
    return value;
}

//==================================================================================================
// Function Name: gluid_state_first_partial_deriv
//   Description: Read a first partial derivative of a single phase state
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
extern "C" double gluid_state_first_partial_deriv(void* state, long of, long wrt, long constant,
                                                  long* errcode, char* message, long length) {
    double value = _HUGE;
    call(errcode, message, length, [&] {
        value = get_state(state).first_partial_deriv(get_parameter(of), get_parameter(wrt),
                                                     get_parameter(constant));
    });
    return value;
}

//==================================================================================================
// Function Name: gluid_state_first_two_phase_deriv
//   Description: Read a first derivative of a two phase state
//     Edit Date: Dec 25th, 2026.
//==================================================================================================
extern "C" double gluid_state_first_two_phase_deriv(void* state, long of, long wrt, long constant,
                                                    long* errcode, char* message, long length) {
    double value = _HUGE;
    call(errcode, message, length, [&] {
        value = get_state(state).first_two_phase_deriv(get_parameter(of), get_parameter(wrt),
                                                       get_parameter(constant));
    });
    return value;
}
