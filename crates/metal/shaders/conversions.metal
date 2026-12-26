// Equal-width maps from one-hot images. Each thread owns one complete element.
// Dispatch exactly one thread per element into a separate destination buffer.
kernel void convert(device const uint2* src [[buffer(0)]],
                    device uint2* dst [[buffer(1)]],
                    constant uint4* p [[buffer(2)]],
                    device const uint2* map [[buffer(3)]],
                    uint i [[thread_position_in_grid]]) {
    uint width = p[0].x;
    uint start = i * width;
    uint4 result = uint4(0);
    for (uint word = 0; word < width; ++word) {
        uint2 value = src[start + word];
        if (p[0].y) {
            // Public inputs only. Each byte position has 256 full images.
            for (uint j = 0; j < 8; ++j) {
                uint byte = (value[j / 4] >> (8 * (j & 3u))) & 255u;
                uint offset = ((word * 8 + j) * 256 + byte) * width;
                result.xy ^= map[offset];
                if (width == 2) result.zw ^= map[offset + 1];
            }
        } else {
            // Fixed address order, independent of all input bits.
            for (uint j = 0; j < 64; ++j) {
                uint mask = 0u - ((value[j / 32] >> (j & 31u)) & 1u);
                uint offset = (word * 64 + j) * width;
                result.xy ^= map[offset] & mask;
                if (width == 2) result.zw ^= map[offset + 1] & mask;
            }
        }
    }
    dst[start] = result.xy;
    if (width == 2) dst[start + 1] = result.zw;
}
