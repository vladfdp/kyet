// Each thread owns one parent and its two children. The host starts with
// one, doubles the grid each level, and orders the levels in point order.
kernel void equality(device uint4* src [[buffer(0)]],
                     constant uint4* p [[buffer(2)]],
                     uint i [[thread_position_in_grid]]) {
    uint4 parent = src[i];
    uint4 child = ext_kara(parent, p[0]);
    src[i] = parent ^ child;
    src[i + p[1].x] = child;
}
