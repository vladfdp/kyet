# Metal acceleration review

**Branch-only evidence. Exclude this directory before any merge.** Keep the last evidence commit accessible. Squashing retains the files at the tip.

[Experiment tracker](experiments.md) · [Decision log](decisions.md)

| Implementation | Milestone | Outcome |
| --- | --- | --- |
| 8fed9c1 | [Device and compiler](001-reference.md) | Runtime MSL and shared readback on Apple M1 |
| 2382e5a15d4701fb90e6a569e52e1cb9bc63ec7d | [Masked reference](001-reference.md) | Two limb layouts passed shared vectors and CPU comparisons |

The branch starts at ae42fa258b8f3d77919b238bc7ee72fe58d6cdba. Review code with `git diff origin/main...HEAD -- . ':(exclude)reports/metal-acceleration/**'`. Run the hardware checks explicitly with `MTL_DEBUG_LAYER=1 cargo test -p kyet-metal -- --ignored --test-threads=1`. Standard workspace tests include the portable checks. See the tracker for outstanding work.
