# Sumcheck review history

**Branch only. Exclude all of `reports/sumcheck/` before landing.** Preserve this evidence at its last report-bearing commit. A squash alone would include it.

[Final synthesis](final.md) · [Expanded scope](expansion.md) · [Phase 1 and 2 synthesis](phases-1-2.md) · [Experiment tracker](experiments.md) · [Decision log](decisions.md)

The 62 numbered reports cover 1,078 [tracked items](experiments.md). The latest results are the [256-setting circuit comparison](061-sc55.md), [larger independent holdout](062-sc56.md) and [phase 5 methods](phase5.md). See the [final synthesis](final.md) for recommendations and their limits. With the full branch history, run `python3 -B reports/sumcheck/audit5.py` from the workspace root to verify the phase 5 archives. The [full checks](final.md#phase-5-verification) include the additional comparisons and earlier audits.

Through SC48 the first 54 reports covered 490 items. The [pre-change review](review-original/review.md), [matched review comparison](051-sc45.md), [persistent workers](052-sc46.md), [generic controls](053-sc47.md) and [fresh-seed worker confirmation](054-sc48.md) remain available.

| Step | Implementation | Evidence | State |
| --- | --- | --- | --- |
| SC01 | `364db7046e6f07c8d440697b06c6da3c72c54956` | [Interactive reference](001-reference.md) | Workspace checks passed |
| SC02 | `df84b15e24e2fd81c4371d9e6dded55f8c6c54e2` | [Phase 1 baseline](002-sc02.md) | 2 runs, checks passed |
| SC03 | `acd6e84121de22b030e0d432eefcd8b5706f98f3` | [Reachability, reuse and pruning](003-sc03.md) | 6 runs, checks passed |
| SC04 | `ab0b33325b7793bb2f24b7e27c59509096284d1f` | [Quadratic products with and without a sum](004-sc04.md) | 6 runs, checks passed |
| SC05 | `4b7ac900ebc38a18b16e6683c2dc52e796d814d7` | [Cubic reconstruction and bounded interpolation](005-sc05.md) | 8 runs, checks passed |
| SC06 | `c665214fe5f674f5a22c2ccdecfb2625997c6f4b` | [Squares of inputs and shared gates](006-sc06.md) | 6 runs, checks passed |
| SC07 | `5f0eef42117855ac41b0e32d1cddecf6179e1e78` | [Full and compressed messages](007-sc07.md) | 4 runs, checks passed |
| SC08 | `221e5c6c7b0a141bbaa241ad07f69dc3f04abe2c` | [Native arithmetic before the field switch](008-sc08.md) | 4 runs, checks passed |
| SC09 | `3f98080ac1cff3c45398da4dbd3af9b3fe683c2e` | [Folding into the next message](009-sc09.md) | 4 runs, checks passed |
| SC10A | `638de8798ed595c749843e88d65f0931162bb265` | [Combined kernels and message formats](010-sc10a.md) | 50 runs, checks passed |
| SC10B | `1f38729bed74cd2bc75d1e1f05b1724d5e09d97c` | [Measured CPU defaults](011-sc10b.md) | 6 runs, checks passed |
| SC09B | `83247d79632f1f2ea30c8592b1c416e6dfc57f9f` | [Fusion across a memory-intensive pause](012-sc09b.md) | 6 runs, checks passed |
| SC09C | `cf6fcbfa1b539e3f4a67f29bb95323ceb65d1e40` | [Matched allocation and reversed cache conditions](013-sc09c.md) | 8 runs, checks passed |
| SC10D | `41d5bf4ea344a54a55ed23910dade59a5929a5a3` | [Derive the sum in the first message](014-sc10d.md) | 8 runs, checks passed |
| SC11 | `57142f6d80b0c396b4fe89f305fafa3847631c65` | [Structured equality without a dense column](015-sc11.md) | 10 runs, checks passed |
| SC12 | `509626bdf2b4ac8f84b0d8b5c66f8231e99eda58` | [Packed input columns and delayed materialization](016-sc12.md) | 12 runs, checks passed |
| SC13 | `bee10257863bdb374727fd746b76c6598267c3d4` | [Weighted and factored batches](017-sc13.md) | 6 runs, checks passed |
| SC15 | `d5a41500ff137e60a6b6642db4117548a15cfa06` | [Scoped CPU workers and serial cutoff](018-sc15.md) | 22 runs, checks passed |
| SC14 | `4f7e45ecb8e78f75eae42dbf8d07a404a830871f` | [Typed product slices and deferred reductions](019-sc14.md) | 26 runs, checks passed |
| SC16 | `eb8f4d317d58edd473277d61d649df478855456c` | [First binding on Metal](020-sc16.md) | Two runs, all outputs checked |
| SC17 | `a38e594b850d0521751f9e534a6a945659b5b31e` | [Screen all explicit CPU options and retest at scale](021-sc17.md) | 4 runs, checks passed |
| SC18 | `6862921bb4b8955ffc855cbbad6a42592c335690` | [Fold a selector sum and recover the original openings](022-sc18.md) | 20 runs, checks passed |
| SC18B | `3be04382600dcd7a68ddb6f4e14bfc327ec25943` | [Reduce weighted product sums over native table slices](023-sc18b.md) | 8 runs, checks passed |
| SC18C | `37750e82d9c55f55e475bfc0c95e02e79dbc7439` | [Check and evaluate products of three input sums](024-sc18c.md) | 8 runs, checks passed |
| SC19 | `69d5b501a09d7274d1419d9a565a7fa9fdc67b9a` | [Paired whole-proof timing](025-sc19.md) | 468 pairs verified |
| SC20 | `72024dbc2299f4c1cd95148cebf03c7906a57e14` | [Prepare the initial sum with structured first messages](026-sc20.md) | 22 runs, checks passed |
| SC21 | `fc009bd29fab2508aa29d5e3c08a5095c18b99fb` | [Recover grouped input openings from packed columns](027-sc21.md) | 8 runs, checks passed |
| SC22 | `499953aed2dab8d104384ec936d209b436f6ab85` | [Typed products through sixteen factors](028-sc22.md) | 14 runs, checks passed |
| SC23 | `7c656468ee477833dc2736ffef7c03b0d8d8aec8` | [Combine typed products, delivery and worker limits](029-sc23.md) | 2 runs, checks passed |
| SC24 | `c6e20dd155924d455ae80b20ee1221c6c84981ed` | [Check automatic product selection on held-out inputs](030-sc24.md) | 4 runs, checks passed |
| SC25 | `5aa72dca147172510951ae6a2cea5d362d8ac9ac` | [Interactive driver, boundary checks and payload estimates](031-sc25.md) | Checks passed |
| SC26 | `996a88da11f2196dcd50ebb9d43ae957436dc241` | [Blockwise selector openings and bounded parity masks](032-sc26.md) | 18 runs, checks passed |
| SC27 | `2d7a89ec5b1a80e56c328ff8557426a1994c716f` | [Threaded product messages and column folds](033-sc27.md) | 12 runs, checks passed |
| SC28 | `c04d60598d32561b03320c50b99e86705e5f853a` | [Typed claim scans and four-statement batches](034-sc28.md) | 20 runs, checks passed |
| SC29 | `cbf6e5f9c4da658dba6097825ffa5e90e77854c9` | [Whole proofs through one million vertices](035-sc29.md) | 14 runs, checks passed |
| SC30 | `440d38bdca48950f8be22e13a0e78d8ec45a73b0` | [Requested heap across whole proofs](036-sc30.md) | 132 records checked |
| SC31 | `886791eafb5bd6fd41afcb9c8918386ec8ab2623` | [Metal first binding in complete proofs](037-sc31.md) | 640 timing blocks verified |
| SC32 | `eb97bb37a9a552c1f2c80920c48b8b745f3c4079` | [Matched constructor totals on the original dense fixtures](038-sc32.md) | 8 runs, checks passed |
| SC33 | `8b4bbc7b892981d2129ac8e57dbe580eb10b80fe` | [Delayed Boolean folds for interactive mixed cubics](039-sc33.md) | 22 runs, checks passed |
| SC34 | `e6b3978d45200536b9e0f97cae5f0765afdc711c` | [Worker counts and minimum range sizes through sixteen workers](040-sc34.md) | 2 runs, checks passed |
| SC35 | `bc4ca11526e5d723705d28f716a496fa5a4356c0` | [Confirm worker choices and measure the full million-vertex grid](041-sc35.md) | 4 runs, checks passed |
| SC36 | `84c2879017ea0e298c7d75446b958e49bdacc582` | [Check local claims and fail on incomplete benchmark configuration](042-sc36.md) | checked |
| SC37 | `ba3a7eb955302a7adebc7206f1e355df9ec29128` | [Freeze the cross-revision review baseline](043-sc37.md) | checked |
| SC38 | `593c8e2182c8ba197fdbf56f36a169bc2c6351b2` | [Skip unreachable work in general circuits](044-sc38.md) | checked |
| SC39 | `f2c990314fd16e9de703d3f374a86318fd266c23` | [Reduce squared lines before squaring](045-sc39.md) | checked |
| SC40 | `8731da9d7112e8444b8a3d05e730c6fe50419534` | [Reuse product scans under affine wrappers](046-sc40.md) | checked |
| SC41 | `8602e79307fb4bf4be099bbe26ca142b0c89620b` | [Preserve automatic dispatch under parallelism](047-sc41.md) | checked |
| SC42 | `c90fb8b4ae033937d23b7cfe07cd8bdb752f9f24` | [Release first-fold forms and retain the final streamed pair](048-sc42.md) | checked |
| SC43 | `24aac3f99f6802ed99d1127046de643f9eb17f81` | [Combine repeated weighted terms and square kernels](049-sc43.md) | checked |
| SC44 | `3c763fc78894f1b8a658d384d52f6f4b8547e24a` | [Reduce mask buckets and scale weights before expansion](050-sc44.md) | checked |
| SC45 | `fe89c8c2c075739b611dc16e1073a13e7ed52a35` | [Verify joint dispatch and memory costs](051-sc45.md) | checked |
| SC46 | `f4d99a5ea05413a1750d1a1b108a25578dd349fd` | [Compare persistent ranges with scoped CPU workers](052-sc46.md) | checked |
| SC47 | `39c474b302f16fe4b9f2d5042e14a392708df714` | [Recheck generic controls against typed dispatch](053-sc47.md) | checked |
| SC48 | `0ed2bf8ca624b8008537f76c568f79a37b4ee122` | [Confirm worker settings with a second seed and reversed traversal](054-sc48.md) | checked |
| SC49 | `c7e2fac39619a9451953e0ed3f19bacdb9f39bcd` | [Large circuit baselines](055-sc49.md) | checked |
| SC50 | `69248d3914e42d569f27803c25ea3542d34b4225` | [Compile and regroup public circuits](056-sc50.md) | checked |
| SC51 | `9066c31c7619db48c4be4b05d5dd359603061901` | [Sparse coefficient demand across the DAG](057-sc51.md) | checked |
| SC52 | `444bdf25af73fcee664d4dbceebaa60d69c85249` | [Materialize affine boundaries with bounded payload](058-sc52.md) | checked |
| SC53 | `4f86e615082d27a7caf51abdd2b41d56b2e9b960` | [Full circuit matrix, heap peaks and same-build repeat](059-sc53.md) | checked |
| SC54 | `6a57f067485c0d75203e2d1e96ec918c1acbe194` | [Skip unproductive regrouping and redundant claim tracking](060-sc54.md) | checked |
| SC55 | `03c3ef6bb275d3c1decc0b2c47b30bb3ca2388b9` | [Independent cost filters and 256 circuit settings](061-sc55.md) | checked |
| SC56 | `44324fc164fee1788b8876722ef958bb382fb133` | [Frozen strategies at 12 and 16 variables](062-sc56.md) | checked |

Start at `ae42fa258b8f3d77919b238bc7ee72fe58d6cdba`. Review the complete sequence with `git log --reverse --oneline ae42fa2..HEAD` and the shipping changes with `git diff ae42fa2...HEAD -- . ':(exclude)reports/sumcheck/**'`. Reproduction commands accompany each report. The phase 1 and 2 audit at 756d79c covered all 160 tracker entries and all 110 runs. The historical [audit script](audit.py) checks the original published data and can also compare the original Criterion batches. Documentation review concluded at `da4437d`. All phase 1 and 2 experiments are complete.

SC35 completed the first series. SC36 and later entries cover independent review findings, new measurements and integration. See the [complete audit and reproduction instructions](final.md#reproduction-and-integration), [18-variable worker sweep](workers.tsv), [20-variable worker sweep](workers20.tsv) and [supplemental audit](next_audit.py). Implementation hashes identify the measured trees. Adjacent evidence commits add observations and checks without changing the measured source. All tracked measurements and reviews are complete. No merge is authorized.
