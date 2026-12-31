// The basis has 128 constant-address columns, each a full 128-bit image.
// Adjacent threads access adjacent elements and share the same column loads.
kernel void scan128(device const uint4* src [[buffer(0)]],
                    device uint4* dst [[buffer(1)]],
                    constant uint4* columns [[buffer(3)]],
                    uint i [[thread_position_in_grid]]) {
    uint4 x = src[i];
    uint4 a = uint4(0u), b = uint4(0u), c = uint4(0u), d = uint4(0u);
    // Four independent XOR chains, one for each input limb. The bit index
    // and column address are constants after unrolling.
    #pragma unroll
    for (uint j = 0; j < 32; ++j) {
        uint4 masks = uint4(0u) - ((x >> j) & 1u);
        a ^= columns[j] & masks.x;
        b ^= columns[32u + j] & masks.y;
        c ^= columns[64u + j] & masks.z;
        d ^= columns[96u + j] & masks.w;
    }
    dst[i] = (a ^ b) ^ (c ^ d);
}
