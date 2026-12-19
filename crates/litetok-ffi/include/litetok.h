#ifndef LITETOK_H
#define LITETOK_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum LitetokStatus {
    LITETOK_OK = 0,
    LITETOK_NULL_POINTER = -1,
    LITETOK_UNKNOWN_TOKENIZER = -2,
    LITETOK_UNKNOWN_MODEL = -3,
    LITETOK_TEXT_TOO_LONG = -4,
    LITETOK_EMPTY_MESSAGE = -5,
    LITETOK_INVALID_UTF8 = -6,
    LITETOK_EXACT_UNAVAILABLE = -7,
    LITETOK_BUFFER_TOO_SMALL = -8,
} LitetokStatus;

const char *litetok_status_message(LitetokStatus status);

size_t litetok_tokenizer_count(void);
LitetokStatus litetok_tokenizer_find(const uint8_t *name, size_t name_len, size_t *out_index);
LitetokStatus litetok_tokenizer_name(size_t index, const uint8_t **out_ptr, size_t *out_len);
LitetokStatus litetok_tokenizer_family(size_t index, const uint8_t **out_ptr, size_t *out_len);
bool litetok_tokenizer_supports_exact(size_t index);

/* Available when built with the `estimate` feature (enabled by default). */
size_t litetok_request_model_count(void);
LitetokStatus litetok_request_model_find(const uint8_t *model, size_t model_len, size_t *out_index);
LitetokStatus litetok_request_model_name(size_t index, const uint8_t **out_ptr, size_t *out_len);

LitetokStatus litetok_count_estimate(
    size_t tokenizer,
    const uint8_t *text,
    size_t text_len,
    size_t *out_tokens
);
LitetokStatus litetok_estimate_single_user(
    size_t model,
    const uint8_t *text,
    size_t text_len,
    size_t *out_tokens
);
LitetokStatus litetok_estimate_single_user_by_name(
    const uint8_t *model,
    size_t model_len,
    const uint8_t *text,
    size_t text_len,
    size_t *out_tokens
);

size_t litetok_prefix_size(void);
size_t litetok_prefix_align(void);
LitetokStatus litetok_prefix_init(size_t tokenizer, uint8_t *state, size_t state_len);
LitetokStatus litetok_prefix_append(
    uint8_t *state,
    size_t state_len,
    const uint8_t *suffix,
    size_t suffix_len
);
LitetokStatus litetok_prefix_estimate(const uint8_t *state, size_t state_len, size_t *out_tokens);
LitetokStatus litetok_prefix_byte_len(const uint8_t *state, size_t state_len, size_t *out_len);

/* Available when built with the `exact` feature. */
LitetokStatus litetok_count_exact(
    size_t tokenizer,
    const uint8_t *text,
    size_t text_len,
    size_t *out_tokens
);
LitetokStatus litetok_encode(
    size_t tokenizer,
    const uint8_t *text,
    size_t text_len,
    uint32_t *out_ids,
    size_t out_cap,
    size_t *out_len
);

#ifdef __cplusplus
}
#endif

#endif /* LITETOK_H */
