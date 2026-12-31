kernel void probe(device uint2* words [[buffer(0)]], uint i [[thread_position_in_grid]]) {
    words[i].x ^= 1u;
}
