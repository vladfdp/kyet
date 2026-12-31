#include <arm_neon.h>
#include <stdint.h>

// Single-core PMULL control. Each row has one twiddle per block, shared
// across both halves of all butterflies within that block.
static inline void cpu_ntt(uint64_t *restrict x, const uint64_t *restrict t, uint32_t n) {
    const poly64x2_t c = vdupq_n_p64(0x1b);
    for (uint32_t h = n / 2; h; h >>= 1) {
        uint32_t blocks = n / (2 * h);
        for (uint32_t j = 0; j < blocks; ++j) {
            uint64_t w = t[blocks - 1 + j];
            uint64_t *lo = x + j * 2 * h;
            uint64_t *hi = lo + h;
            for (uint32_t k = 0; k < h; ++k) {
                poly128_t p = vmull_p64(hi[k], w);
                poly128_t m = vmull_high_p64(vreinterpretq_p64_p128(p), c);
                poly128_t r = vmull_high_p64(vreinterpretq_p64_p128(m), c);
                lo[k] ^= (uint64_t)(p ^ m ^ r);
                hi[k] ^= lo[k];
            }
        }
    }
}

// Stronger resident control. Retain each pair in vector registers and keep
// the two independent carryless reduction chains separate until packing.
static inline uint64x2_t pair_mul(uint64x2_t b, uint64x2_t t) {
    const poly64x2_t c = vdupq_n_p64(0x1b);
    poly128_t p = vmull_p64(vgetq_lane_u64(b, 0), vgetq_lane_u64(t, 0));
    poly128_t q = vmull_high_p64(vreinterpretq_p64_u64(b), vreinterpretq_p64_u64(t));
    poly128_t r = vmull_high_p64(vreinterpretq_p64_p128(p), c);
    poly128_t s = vmull_high_p64(vreinterpretq_p64_p128(q), c);
    p ^= r ^ vmull_high_p64(vreinterpretq_p64_p128(r), c);
    q ^= s ^ vmull_high_p64(vreinterpretq_p64_p128(s), c);
    return vzip1q_u64(vreinterpretq_u64_p128(p), vreinterpretq_u64_p128(q));
}

static inline void cpu_pair_ntt(uint64_t *restrict x, const uint64_t *restrict t, uint32_t n) {
    if (n < 4) {
        cpu_ntt(x, t, n);
        return;
    }
    for (uint32_t h = n / 2; h >= 2; h >>= 1) {
        uint32_t blocks = n / (2 * h);
        for (uint32_t j = 0; j < blocks; ++j) {
            uint64x2_t w = vdupq_n_u64(t[blocks - 1 + j]);
            uint64_t *lo = x + j * 2 * h;
            uint64_t *hi = lo + h;
            #pragma clang loop unroll_count(4)
            for (uint32_t k = 0; k < h; k += 2) {
                uint64x2_t b = vld1q_u64(hi + k);
                uint64x2_t a = veorq_u64(vld1q_u64(lo + k), pair_mul(b, w));
                vst1q_u64(lo + k, a);
                vst1q_u64(hi + k, veorq_u64(b, a));
            }
        }
    }
    for (uint32_t i = 0; i < n; i += 4) {
        uint64x2x2_t ab = vld2q_u64(x + i);
        uint64x2_t w = vld1q_u64(t + n / 2 - 1 + i / 2);
        ab.val[0] = veorq_u64(ab.val[0], pair_mul(ab.val[1], w));
        ab.val[1] = veorq_u64(ab.val[0], ab.val[1]);
        vst2q_u64(x + i, ab);
    }
}
