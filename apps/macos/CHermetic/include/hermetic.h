#ifndef HERMETIC_H
#define HERMETIC_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct HermeticResponse HermeticResponse;
typedef int32_t HermeticStatus;

enum {
  HERMETIC_STATUS_OK = 0,
  HERMETIC_STATUS_INVALID_ARGUMENT = 1,
  HERMETIC_STATUS_UNSUPPORTED_PROTOCOL = 2,
  HERMETIC_STATUS_INTERNAL_FAILURE = 3,
};

uint32_t hermetic_protocol_version(void);

// `input` is borrowed for the duration of this call. On success,
// `out_response` receives a Rust-owned handle. Release it exactly once with
// `hermetic_response_free`. On failure, `out_response` is set to null.
HermeticStatus hermetic_handle_command(const uint8_t *input, size_t input_len,
                                       HermeticResponse **out_response);

// Returned bytes are borrowed and remain valid until the response is freed.
const uint8_t *hermetic_response_bytes(const HermeticResponse *response);
size_t hermetic_response_len(const HermeticResponse *response);

// A null response is ignored. A non-null response must be released exactly
// once and must not be used afterwards.
void hermetic_response_free(HermeticResponse *response);

#ifdef __cplusplus
}
#endif

#endif

