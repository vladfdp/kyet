#include <metal_stdlib>
using namespace metal;

// One thread per adjacent pair in contiguous, even-length Binary64 columns.
// The two lanes represent the constant and linear coordinates of the challenge.
// X^64 = X^4 + X^3 + X + 1 in the base field.
#ifdef USE_ULONG
kernel void fold(device const ulong2 *pairs [[buffer(0)]],
                 device ulong2 *output [[buffer(1)]],
                 constant ulong2 &challenge [[buffer(2)]],
                 constant uint &count [[buffer(3)]],
                 uint i [[thread_position_in_grid]]) {
    if (i >= count) return;
    ulong2 ab = pairs[i];
    ulong delta = ab.x ^ ab.y;
    ulong2 acc = ulong2(ab.x, 0);
    ulong2 r = challenge;
    for (uint j = 0; j < 64; ++j) {
        acc ^= r & (0ul - (delta & 1ul));
        r = (r << 1) ^ ((0ul - (r >> 63)) & 0x1bul);
        delta >>= 1;
    }
    output[i] = acc;
}
#else
kernel void fold(device const uint4 *pairs [[buffer(0)]],
                 device uint4 *output [[buffer(1)]],
                 constant uint4 &challenge [[buffer(2)]],
                 constant uint &count [[buffer(3)]],
                 uint i [[thread_position_in_grid]]) {
    if (i >= count) return;
    uint4 ab = pairs[i];
    uint2 delta = ab.xy ^ ab.zw;
    uint4 acc = uint4(ab.xy, 0u, 0u);
    uint4 r = challenge;
    for (uint limb = 0; limb < 2; ++limb) {
        uint bits = delta[limb];
        for (uint j = 0; j < 32; ++j) {
            acc ^= r & (0u - (bits & 1u));
            // Swap each low/high pair. A carry from the high limb reduces
            // by 0x1b and a carry from the low limb shifts into its neighbor.
            uint4 carry = r.yxwz >> 31;
            r = (r << 1) ^ ((0u - carry) & uint4(0x1bu, 1u, 0x1bu, 1u));
            bits >>= 1;
        }
    }
    output[i] = acc;
}
#endif
