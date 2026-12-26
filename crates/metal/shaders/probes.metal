// Test-only arithmetic readback. Each thread consumes two extension elements.
// Save intermediate words before any reduction can mask an error in them.
kernel void product_probe(device const uint4* src [[buffer(0)]],
                          device uint4* dst [[buffer(1)]],
                          uint i [[thread_position_in_grid]]) {
    uint4 a = src[2 * i];
    uint4 b = src[2 * i + 1];
    uint out = 7 * i;
    dst[out] = uint4(spaced(a.x, b.x), spaced(a.y, b.y));
    dst[out + 1] = uint4(spaced(a.x ^ a.y, b.x ^ b.y), kara(a.xy, b.xy));
    dst[out + 2] = raw_kara(a.xy, b.xy);
    dst[out + 3] = uint4(ref32(a.xy, b.xy), ref64(a.xy, b.xy));
    dst[out + 4] = ext32(a, b);
    dst[out + 5] = ext64(a, b);
    dst[out + 6] = ext_kara(a, b);
}
