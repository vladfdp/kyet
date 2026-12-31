//! Frozen choices for independent inputs.
// Fixed before testing the larger cubes and the independent seed.
pub(super) fn held_out(name: &str) -> (u8, u8) {
    match name {
        "copies" => (79, 95),
        "reversed" => (79, 95),
        "shared" => (206, 207),
        "grid" => (71, 198),
        "cancel" => (47, 60),
        "powers" => (108, 124),
        "affine" => (76, 221),
        "chain" => (208, 222),
        "diamonds" => (111, 111),
        "distinct" => (66, 211),
        _ => unreachable!(),
    }
}
