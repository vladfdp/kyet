// Each 16-byte source slot holds two Binary64 entries. Bind bit zero in
// each slot before binding bit one across the resulting extension values.
kernel void early(device const uint4* src [[buffer(0)]],
                  device uint4* dst [[buffer(1)]],
                  constant uint4* p [[buffer(2)]],
                  uint i [[thread_position_in_grid]]) {
    uint4 a = mixed_kara(src[2 * i], p[0]);
    uint4 b = mixed_kara(src[2 * i + 1], p[0]);
    dst[i] = a ^ ext_kara(a ^ b, p[1]);
}
