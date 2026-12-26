// One 16-byte slot holds either a pair of Binary64 inputs or its result.
// Each exact-grid thread reads and replaces only its own slot.
kernel void inplace(device uint4* src [[buffer(0)]],
                    constant uint4* p [[buffer(2)]],
                    uint i [[thread_position_in_grid]]) {
    uint4 ab = src[i];
    src[i] = mixed_kara(ab, p[0]);
}

// After each pass only even live slots remain. The host doubles the stride
// and halves the grid. Each table contains a whole number of stride pairs,
// so flattening the grid preserves the pitch and never crosses a boundary.
kernel void strided(device uint4* src [[buffer(0)]],
                    constant uint4* p [[buffer(2)]],
                    uint i [[thread_position_in_grid]]) {
    uint stride = p[1].x;
    uint left = 2u * i * stride;
    uint4 a = src[left];
    uint4 b = src[left + stride];
    src[left] = a ^ ext_kara(a ^ b, p[0]);
}
