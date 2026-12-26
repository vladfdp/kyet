// Dispatch exactly one thread per output. Each source table still has an
// even number of entries, so a flattened pair never crosses a table edge.
kernel void dense(device const uint4* src [[buffer(0)]],
                  device uint4* dst [[buffer(1)]],
                  constant uint4* p [[buffer(2)]],
                  uint i [[thread_position_in_grid]]) {
    uint4 a = src[2 * i];
    uint4 b = src[2 * i + 1];
    dst[i] = a ^ ext_kara(a ^ b, p[0]);
}
