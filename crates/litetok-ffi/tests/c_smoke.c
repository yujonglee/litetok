#include <assert.h>
#include <stdlib.h>
#include <string.h>
#include "litetok.h"

int main(void) {
    assert(litetok_tokenizer_count() > 0);
    assert(strcmp(litetok_status_message(LITETOK_STATUS_OK), "ok") == 0);

    size_t idx = 0;
    const char *name = "o200k_base";
    assert(
        litetok_tokenizer_find((const uint8_t *)name, strlen(name), &idx) == LITETOK_STATUS_OK
    );

    const uint8_t *out_ptr = NULL;
    size_t out_len = 0;
    assert(litetok_tokenizer_name(idx, &out_ptr, &out_len) == LITETOK_STATUS_OK);
    assert(out_len == strlen(name));
    assert(memcmp(out_ptr, name, out_len) == 0);

    assert(litetok_tokenizer_family(idx, &out_ptr, &out_len) == LITETOK_STATUS_OK);
    assert(out_len > 0);

#ifdef LITETOK_ESTIMATE
    const char *text = "Hello, world!";
    size_t est = 0;
    assert(
        litetok_count_estimate(idx, (const uint8_t *)text, strlen(text), &est) == LITETOK_STATUS_OK
    );
    assert(est > 0);

    size_t psize = litetok_prefix_size();
    assert(psize > 0);
    assert(litetok_prefix_align() > 0);

    uint8_t *state = (uint8_t *)malloc(psize);
    assert(state != NULL);
    assert(litetok_prefix_init(idx, state, psize) == LITETOK_STATUS_OK);
    assert(litetok_prefix_append(state, psize, (const uint8_t *)"Hello, ", 7) == LITETOK_STATUS_OK);
    assert(litetok_prefix_append(state, psize, (const uint8_t *)"world!", 6) == LITETOK_STATUS_OK);

    size_t pest = 0;
    size_t plen = 0;
    assert(litetok_prefix_estimate(state, psize, &pest) == LITETOK_STATUS_OK);
    assert(litetok_prefix_byte_len(state, psize, &plen) == LITETOK_STATUS_OK);
    assert(pest == est);
    assert(plen == strlen(text));
    free(state);
#endif

#ifdef LITETOK_EXACT
    assert(litetok_tokenizer_supports_exact(idx));
    const char *exact_text = "Hello, world!";
    size_t exact = 0;
    assert(
        litetok_count_exact(idx, (const uint8_t *)exact_text, strlen(exact_text), &exact)
        == LITETOK_STATUS_OK
    );
    assert(exact == 4);

    size_t len = 0;
    assert(
        litetok_encode(idx, (const uint8_t *)exact_text, strlen(exact_text), NULL, 0, &len)
        == LITETOK_STATUS_BUFFER_TOO_SMALL
    );
    assert(len == 4);

    uint32_t ids[4] = {0};
    assert(
        litetok_encode(idx, (const uint8_t *)exact_text, strlen(exact_text), ids, 4, &len)
        == LITETOK_STATUS_OK
    );
    assert(ids[0] == 13225 && ids[1] == 11 && ids[2] == 2375 && ids[3] == 0);
#endif

    return 0;
}
