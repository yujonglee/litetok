#include <assert.h>
#include <stdlib.h>
#include <string.h>
#include "stopdividingbyfour.h"

int main(void) {
    assert(stopdividingbyfour_tokenizer_count() > 0);
    assert(strcmp(stopdividingbyfour_status_message(STOP_DIVIDING_BY_FOUR_STATUS_OK), "ok") == 0);
    assert(STOP_DIVIDING_BY_FOUR_IMAGE_DETAIL_HIGH == 2);
    assert(STOP_DIVIDING_BY_FOUR_VIDEO_RESOLUTION_DEFAULT == 0);

    size_t idx = 0;
    const char *name = "o200k_base";
    assert(
        stopdividingbyfour_tokenizer_find((const uint8_t *)name, strlen(name), &idx) == STOP_DIVIDING_BY_FOUR_STATUS_OK
    );

    const uint8_t *out_ptr = NULL;
    size_t out_len = 0;
    assert(stopdividingbyfour_tokenizer_name(idx, &out_ptr, &out_len) == STOP_DIVIDING_BY_FOUR_STATUS_OK);
    assert(out_len == strlen(name));
    assert(memcmp(out_ptr, name, out_len) == 0);

    assert(stopdividingbyfour_tokenizer_family(idx, &out_ptr, &out_len) == STOP_DIVIDING_BY_FOUR_STATUS_OK);
    assert(out_len > 0);

#ifdef STOPDIVIDINGBYFOUR_ESTIMATE
    const char *text = "Hello, world!";
    size_t est = 0;
    assert(
        stopdividingbyfour_count_estimate(idx, (const uint8_t *)text, strlen(text), &est) == STOP_DIVIDING_BY_FOUR_STATUS_OK
    );
    assert(est > 0);

    const char *model = "gemini-3.8-flash";
    StopDividingByFourTextEstimate raw;
    assert(stopdividingbyfour_estimate_text((const uint8_t *)model, strlen(model),
                                           (const uint8_t *)text, strlen(text), &raw)
           == STOP_DIVIDING_BY_FOUR_STATUS_OK);
    assert(raw.count == est && raw.fallback == STOP_DIVIDING_BY_FOUR_TEXT_FALLBACK_UNKNOWN_MODEL);
    assert(raw.estimator_len == strlen(name) && memcmp(raw.estimator, name, strlen(name)) == 0);

    const char *body = "{\"model\":\"claude-sonnet-5-5\",\"messages\":[{\"role\":\"user\",\"content\":\"Hello, Claude\"}]}";
    StopDividingByFourRequestEstimate request;
    assert(stopdividingbyfour_estimate_messages((const uint8_t *)body, strlen(body), &request)
           == STOP_DIVIDING_BY_FOUR_STATUS_OK);
    assert(request.calibrated && request.total == request.text + request.overhead);
    assert(request.total == 13);

    size_t psize = stopdividingbyfour_prefix_size();
    assert(psize > 0);
    assert(stopdividingbyfour_prefix_align() > 0);

    uint8_t *state = (uint8_t *)malloc(psize);
    assert(state != NULL);
    assert(stopdividingbyfour_prefix_init(idx, state, psize) == STOP_DIVIDING_BY_FOUR_STATUS_OK);
    assert(stopdividingbyfour_prefix_append(state, psize, (const uint8_t *)"Hello, ", 7) == STOP_DIVIDING_BY_FOUR_STATUS_OK);
    assert(stopdividingbyfour_prefix_append(state, psize, (const uint8_t *)"world!", 6) == STOP_DIVIDING_BY_FOUR_STATUS_OK);

    size_t pest = 0;
    size_t plen = 0;
    assert(stopdividingbyfour_prefix_estimate(state, psize, &pest) == STOP_DIVIDING_BY_FOUR_STATUS_OK);
    assert(stopdividingbyfour_prefix_byte_len(state, psize, &plen) == STOP_DIVIDING_BY_FOUR_STATUS_OK);
    assert(pest == est);
    assert(plen == strlen(text));
    free(state);
#endif

#ifdef STOPDIVIDINGBYFOUR_EXACT
    assert(stopdividingbyfour_tokenizer_supports_exact(idx));
    const char *exact_text = "Hello, world!";
    size_t exact = 0;
    assert(
        stopdividingbyfour_count_exact(idx, (const uint8_t *)exact_text, strlen(exact_text), &exact)
        == STOP_DIVIDING_BY_FOUR_STATUS_OK
    );
    assert(exact == 4);

    size_t len = 0;
    assert(
        stopdividingbyfour_encode(idx, (const uint8_t *)exact_text, strlen(exact_text), NULL, 0, &len)
        == STOP_DIVIDING_BY_FOUR_STATUS_BUFFER_TOO_SMALL
    );
    assert(len == 4);

    uint32_t ids[4] = {0};
    assert(
        stopdividingbyfour_encode(idx, (const uint8_t *)exact_text, strlen(exact_text), ids, 4, &len)
        == STOP_DIVIDING_BY_FOUR_STATUS_OK
    );
    assert(ids[0] == 13225 && ids[1] == 11 && ids[2] == 2375 && ids[3] == 0);
#endif

    return 0;
}
