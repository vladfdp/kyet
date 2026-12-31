# Experiment tracker

Each row names a separate check or comparison. The run tables linked by each report expand workload, stage, variant and size into individual observations. Representative sizes are 8, 12 and 16 variables, with 18 added for mixed10. Later scale tests reach 20 variables. The [CPU matrix](matrix.tsv), [product grid](grid.tsv), [18-variable worker grid](workers.tsv) and [20-variable worker grid](workers20.tsv) give individual IDs for the larger grouped rows. Tail, validation and algebra tests use the stated smaller cases. SC09B and SC09C followed the combined selection review to isolate memory pressure. See the [final assessment](final.md) for reproduction and scope.

For the review follow-up, [joint comparisons](review-matrix.tsv), [isolated changes](factors.tsv), [allocator deltas](heap-delta.tsv), [worker methods](pool-results.tsv), [generic controls](generic-results.tsv) and [the second worker seed](confirmation.tsv) give every matched case, including losses. Their reports link the source records and replay instructions.

For phase 5 see [methods and mask numbering](phase5.md) and each numbered report. Each timing table expands the tracker into exact per-size, graph and mode cells. SC53 and SC54 use a shared cost flag. SC55 crosses independent cost flags and preserves IDs below 128. SC56 freezes one choice per family and reuse policy before changing inputs.

| Case | Work | Owner | Needs | Reviewer | Status | Implementation | Checks, run and evidence |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SC01.01 | IDs and topology | Circuit | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.02 | checked degree and live resource limits | Circuit | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.03 | indexed weights, repetition and empty cases | Circuit | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.04 | F2 embeddings and 00/01/10/11 | Tables | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.05 | Binary64 fold | Tables | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.06 | Quadratic128 fold | Tables | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.07 | single switch even at zero or one | Tables | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.08 | in-place capacity | Tables | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.09 | interactive transitions | Coordinator | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.10 | zero variables | Coordinator | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.11 | constant-only rounds | Coordinator | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.12 | two-table product | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.13 | shared heterogeneous graph | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.14 | direct equality enumeration at d+1 points | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.15 | remaining claims and terminal inputs | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.16 | Tower2 square cancellation | Circuit | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.17 | genuine cubic | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.18 | shared reduction vector | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.19 | bad shapes and IDs | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.20 | incorrect endpoints | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.21 | excess degree with correct endpoints | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.22 | constant shift | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.23 | false terminal values | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC01.24 | deterministic example | Oracle | base | Coordinator + peers | passed | 364db70 | [workspace + example](001-reference.md) |
| SC02.01 | linear | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.02 | product | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.03 | square | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.04 | shared_square | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.05 | cubic | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.06 | factored | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.07 | shared | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.08 | expanded | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.09 | unused | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.10 | degree8 | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.11 | flat | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.12 | mixed | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.13 | mixed10 | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.14 | permuted | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.15 | constant | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.16 | legacy product round | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.17 | initial claim | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.18 | first message | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.19 | first bind | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.20 | later rounds | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.21 | terminal check | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.22 | supplied claim proof | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.23 | end-to-end proof | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.24 | conversion | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC02.25 | fixed alpha scaling | Coordinator | SC01 | Oracle | verified | df84b15 | [checks + sc02-base series](002-sc02.md) |
| SC03.01 | reachable gate order | Circuit | SC02 | Tables | verified | acd6e84 | [checks + sc03-ref series](003-sc03.md) |
| SC03.02 | unreachable gates | Circuit | SC02 | Tables | verified | acd6e84 | [checks + sc03-ref series](003-sc03.md) |
| SC03.03 | shared consumers | Circuit | SC02 | Tables | verified | acd6e84 | [checks + sc03-ref series](003-sc03.md) |
| SC03.04 | last-use slot reuse | Circuit | SC02 | Tables | verified | acd6e84 | [checks + sc03-ref series](003-sc03.md) |
| SC03.05 | allocation and peak bytes | Circuit | SC02 | Tables | verified | acd6e84 | [checks + sc03-ref series](003-sc03.md) |
| SC03.06 | backwards coefficient pruning | Circuit | SC02 | Tables | verified | acd6e84 | [checks + sc03-ref series](003-sc03.md) |
| SC03.07 | pruning union at shared nodes | Circuit | SC02 | Tables | verified | acd6e84 | [checks + sc03-ref series](003-sc03.md) |
| SC04.01 | quadratic full | Oracle | SC02 | Coordinator | verified | ab0b333 | [checks + sc04-ref series](004-sc04.md) |
| SC04.02 | three products supplied | Oracle | SC02 | Coordinator | verified | ab0b333 | [checks + sc04-ref series](004-sc04.md) |
| SC04.03 | three products end-to-end | Oracle | SC02 | Coordinator | verified | ab0b333 | [checks + sc04-ref series](004-sc04.md) |
| SC04.04 | two plus supplied claim | Oracle | SC02 | Coordinator | verified | ab0b333 | [checks + sc04-ref series](004-sc04.md) |
| SC04.05 | two plus computed claim | Oracle | SC02 | Coordinator | verified | ab0b333 | [checks + sc04-ref series](004-sc04.md) |
| SC04.06 | internal product fallback | Oracle | SC02 | Coordinator | verified | ab0b333 | [checks + sc04-ref series](004-sc04.md) |
| SC05.01 | cubic full | Oracle | SC04 | Coordinator | verified | 4b7ac90 | [checks + sc05-ref series](005-sc05.md) |
| SC05.02 | seven products supplied | Oracle | SC04 | Coordinator | verified | 4b7ac90 | [checks + sc05-ref series](005-sc05.md) |
| SC05.03 | seven products end-to-end | Oracle | SC04 | Coordinator | verified | 4b7ac90 | [checks + sc05-ref series](005-sc05.md) |
| SC05.04 | fixed alpha supplied | Oracle | SC04 | Coordinator | verified | 4b7ac90 | [checks + sc05-ref series](005-sc05.md) |
| SC05.05 | fixed alpha end-to-end | Oracle | SC04 | Coordinator | verified | 4b7ac90 | [checks + sc05-ref series](005-sc05.md) |
| SC05.06 | fixed scaling | Coordinator + Oracle | SC02 + SC04 | Tables | verified | df84b15 + 4b7ac90 | [sc02-base scaling](002-sc02.md) and [sc05-alpha in context](005-sc05.md) |
| SC05.07 | higher degree convolution | Oracle | SC04 | Coordinator | verified | 4b7ac90 | [checks + sc05-ref series](005-sc05.md) |
| SC05.08 | higher degree interpolation | Oracle | SC04 | Coordinator | verified | 4b7ac90 | [checks + sc05-ref series](005-sc05.md) |
| SC05.09 | out-of-range fallback | Oracle | SC04 | Coordinator | verified | 4b7ac90 | [checks + sc05-ref series](005-sc05.md) |
| SC06.01 | root square | Circuit | SC03 | Tables | verified | c665214 | [checks + sc06-ref series](006-sc06.md) |
| SC06.02 | shared internal square | Circuit | SC03 | Tables | verified | c665214 | [checks + sc06-ref series](006-sc06.md) |
| SC06.03 | repeated factors | Circuit | SC03 | Tables | verified | c665214 | [checks + sc06-ref series](006-sc06.md) |
| SC06.04 | cancellation | Circuit | SC03 | Tables | verified | c665214 | [checks + sc06-ref series](006-sc06.md) |
| SC06.05 | off-cube coefficients | Circuit | SC03 | Tables | verified | c665214 | [checks + sc06-ref series](006-sc06.md) |
| SC07.01 | normalized full | Coordinator | SC02 | Oracle | verified | 5f0eef4 | [checks + sc07-ref series](007-sc07.md) |
| SC07.02 | fixed full element count | Coordinator | SC02 | Oracle | verified | 5f0eef4 | [checks + sc07-ref series](007-sc07.md) |
| SC07.03 | compressed | Coordinator | SC02 | Oracle | verified | 5f0eef4 | [checks + sc07-ref series](007-sc07.md) |
| SC07.04 | degree zero | Coordinator | SC02 | Oracle | verified | 5f0eef4 | [checks + sc07-ref series](007-sc07.md) |
| SC07.05 | degree one | Coordinator | SC02 | Oracle | verified | 5f0eef4 | [checks + sc07-ref series](007-sc07.md) |
| SC07.06 | zero padding | Coordinator | SC02 | Oracle | verified | 5f0eef4 | [checks + sc07-ref series](007-sc07.md) |
| SC07.07 | cancellation | Coordinator | SC02 | Oracle | verified | 5f0eef4 | [checks + sc07-ref series](007-sc07.md) |
| SC07.08 | bad widths | Coordinator | SC02 | Oracle | verified | 5f0eef4 | [checks + sc07-ref series](007-sc07.md) |
| SC07.09 | wrong claim | Coordinator | SC02 | Oracle | verified | 5f0eef4 | [checks + sc07-ref series](007-sc07.md) |
| SC07.10 | terminal tampering | Coordinator | SC02 | Oracle | verified | 5f0eef4 | [checks + sc07-ref series](007-sc07.md) |
| SC08.01 | widened pairs | Tables | SC02 | Circuit | verified | 221e5c6 | [checks + sc08-ref series](008-sc08.md) |
| SC08.02 | bit selection | Tables | SC02 | Circuit | verified | 221e5c6 | [checks + sc08-ref series](008-sc08.md) |
| SC08.03 | base product | Tables | SC02 | Circuit | verified | 221e5c6 | [checks + sc08-ref series](008-sc08.md) |
| SC08.04 | mixed multiplication | Tables | SC02 | Circuit | verified | 221e5c6 | [checks + sc08-ref series](008-sc08.md) |
| SC08.05 | extension constant | Tables | SC02 | Circuit | verified | 221e5c6 | [checks + sc08-ref series](008-sc08.md) |
| SC08.06 | permutation | Tables | SC02 | Circuit | verified | 221e5c6 | [checks + sc08-ref series](008-sc08.md) |
| SC08.07 | conversion | Tables | SC02 | Circuit | verified | 221e5c6 | [checks + sc08-ref series](008-sc08.md) |
| SC08.08 | one switch | Tables | SC02 | Circuit | verified | 221e5c6 | [checks + sc08-ref series](008-sc08.md) |
| SC08.09 | ten-column scale | Tables | SC02 | Circuit | verified | 221e5c6 | [checks + sc08-ref series](008-sc08.md) |
| SC09.01 | separate scans | Tables | SC02 | Circuit | verified | 3f98080 | [checks + sc09-ref series](009-sc09.md) |
| SC09.02 | fused first | Tables | SC02 | Circuit | verified | 3f98080 | [checks + sc09-ref series](009-sc09.md) |
| SC09.03 | fused later | Tables | SC02 | Circuit | verified | 3f98080 | [checks + sc09-ref series](009-sc09.md) |
| SC09.04 | length four | Tables | SC02 | Circuit | verified | 3f98080 | [checks + sc09-ref series](009-sc09.md) |
| SC09.05 | terminal only | Tables | SC02 | Circuit | verified | 3f98080 | [checks + sc09-ref series](009-sc09.md) |
| SC09.06 | pending cache | Tables | SC02 | Circuit | verified | 3f98080 | [checks + sc09-ref series](009-sc09.md) |
| SC09.07 | memory traffic | Tables | SC02 | Circuit | verified | 3f98080 | [checks + sc09-ref series](009-sc09.md) |
| SC10.01 | native plus fusion | Coordinator | SC03–09 | Peers | verified | 638de87 | [checks + sc10a-ref series](010-sc10a.md) |
| SC10.02 | reuse plus shared squares | Coordinator | SC03–09 | Peers | verified | 638de87 | [checks + sc10a-ref series](010-sc10a.md) |
| SC10.03 | quadratic plus compression | Coordinator | SC03–09 | Peers | verified | 638de87 | [checks + sc10a-ref series](010-sc10a.md) |
| SC10.04 | cubic plus compression | Coordinator | SC03–09 | Peers | verified | 638de87 | [checks + sc10a-ref series](010-sc10a.md) |
| SC10.05 | fallbacks | Coordinator | SC03–09 | Peers | verified | 638de87 | [checks + sc10a-ref series](010-sc10a.md) |
| SC10.06 | automatic selection | Coordinator | SC03–09 | Peers | verified | 1f38729 | [checks + sc10b-ref series](011-sc10b.md) |
| SC10.07 | default versus full reference | Coordinator | SC03–09 | Peers | verified | 1f38729 | [checks + sc10b-ref series](011-sc10b.md) |
| SC10.08 | regressions | Coordinator | SC03–09 | Peers | verified | 1f38729 | [checks + sc10b-ref series](011-sc10b.md) |
| SC10.09 | independent audit | Tables | SC01–10 and SC09B/C | Oracle + Circuit | verified | d7430b8 | [acceptance and raw audit](phases-1-2.md) |
| SC10.A01 | reference in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-ref](010-sc10a.md) |
| SC10.A02 | native in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-nat](010-sc10a.md) |
| SC10.A03 | fused in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-fuse](010-sc10a.md) |
| SC10.A04 | native+fused in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-nf](010-sc10a.md) |
| SC10.A05 | schedule in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-sched](010-sc10a.md) |
| SC10.A06 | squares in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-sq](010-sc10a.md) |
| SC10.A07 | schedule+squares in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-ss](010-sc10a.md) |
| SC10.A08 | prune+squares in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-ps](010-sc10a.md) |
| SC10.A09 | q3 in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-q3](010-sc10a.md) |
| SC10.A10 | q3+compressed in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-q3c](010-sc10a.md) |
| SC10.A11 | q2 in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-q2](010-sc10a.md) |
| SC10.A12 | q2+compressed in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-q2c](010-sc10a.md) |
| SC10.A13 | q2+fused in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-q2f](010-sc10a.md) |
| SC10.A14 | q2+fused+compressed in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-q2fc](010-sc10a.md) |
| SC10.A15 | c7 in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-c7](010-sc10a.md) |
| SC10.A16 | c7+compressed in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-c7c](010-sc10a.md) |
| SC10.A17 | c7+fused in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-c7f](010-sc10a.md) |
| SC10.A18 | c7+native in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-c7n](010-sc10a.md) |
| SC10.A19 | c7+native+fused in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-c7nf](010-sc10a.md) |
| SC10.A20 | c7+fused+compressed in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-c7fc](010-sc10a.md) |
| SC10.A21 | alpha in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-alpha](010-sc10a.md) |
| SC10.A22 | alpha+compressed in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-ac](010-sc10a.md) |
| SC10.A23 | native+squares in both orders | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-ns](010-sc10a.md) |
| SC10.A24 | c7 repeat r and s | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-c7r](010-sc10a.md) |
| SC10.A25 | c7+native repeat r and s | Coordinator | SC03–09 | Circuit + Tables | verified | 638de87 | [checks and sc10a-c7nr](010-sc10a.md) |
| SC10.B01 | reference with supplied sum | Coordinator | SC10A | Circuit + Tables + Oracle | verified | 1f38729 | [tests and sc10b-ref](011-sc10b.md) |
| SC10.B02 | reference including scan | Coordinator | SC10A | Circuit + Tables + Oracle | verified | 1f38729 | [tests and sc10b-ref](011-sc10b.md) |
| SC10.B03 | new with verifier sum supplied | Coordinator | SC10A | Circuit + Tables + Oracle | verified | 1f38729 | [tests and sc10b-default](011-sc10b.md) |
| SC10.B04 | new including scan | Coordinator | SC10A | Circuit + Tables + Oracle | verified | 1f38729 | [tests and sc10b-default](011-sc10b.md) |
| SC10.B05 | with_claim supplied | Coordinator | SC10A | Circuit + Tables + Oracle | verified | 1f38729 | [tests and sc10b-with_claim](011-sc10b.md) |
| SC10.B06 | with_claim including scan | Coordinator | SC10A | Circuit + Tables + Oracle | verified | 1f38729 | [tests and sc10b-with_claim](011-sc10b.md) |
| SC10.B07 | base holdout with complementary seed | Coordinator | SC10A | Circuit + Tables + Oracle | verified | 1f38729 | [tests and sc10b-default](011-sc10b.md) |
| SC10.B08 | extension-only cubic with complementary seed | Coordinator | SC10A | Circuit + Tables + Oracle | verified | 1f38729 | [tests and sc10b-with_claim](011-sc10b.md) |
| SC10.B09 | degree zero dispatch control | Coordinator | SC10A | Circuit + Tables + Oracle | verified | 1f38729 | [tests and sc10b-default](011-sc10b.md) |
| SC10.B10 | degree 8/9 dispatch boundary | Coordinator | SC10A | Circuit + Tables + Oracle | verified | 1f38729 | [selection unit tests](011-sc10b.md) |
| SC10.B11 | unreachable nonlinear square fallback | Coordinator | SC10A | Circuit + Tables + Oracle | verified | 1f38729 | [selection unit tests](011-sc10b.md) |
| SC09B.01 | reference adjacent | Coordinator | SC09 + SC10B | Oracle + Tables | verified | 83247d7 | [checks and sc09b-ref](012-sc09b.md) |
| SC09B.02 | reference pressure | Coordinator | SC09 + SC10B | Oracle + Tables | verified | 83247d7 | [checks and sc09b-ref](012-sc09b.md) |
| SC09B.03 | reference total | Coordinator | SC09 + SC10B | Oracle + Tables | verified | 83247d7 | [checks and sc09b-ref](012-sc09b.md) |
| SC09B.04 | fused adjacent | Coordinator | SC09 + SC10B | Oracle + Tables | verified | 83247d7 | [checks and sc09b-fused](012-sc09b.md) |
| SC09B.05 | fused pressure | Coordinator | SC09 + SC10B | Oracle + Tables | verified | 83247d7 | [checks and sc09b-fused](012-sc09b.md) |
| SC09B.06 | fused total | Coordinator | SC09 + SC10B | Oracle + Tables | verified | 83247d7 | [checks and sc09b-fused](012-sc09b.md) |
| SC09B.07 | default adjacent | Coordinator | SC09 + SC10B | Oracle + Tables | verified | 83247d7 | [checks and sc09b-default](012-sc09b.md) |
| SC09B.08 | default pressure | Coordinator | SC09 + SC10B | Oracle + Tables | verified | 83247d7 | [checks and sc09b-default](012-sc09b.md) |
| SC09B.09 | default total | Coordinator | SC09 + SC10B | Oracle + Tables | verified | 83247d7 | [checks and sc09b-default](012-sc09b.md) |
| SC09C.01 | reference adjacent | Coordinator | SC09 + SC10B | Oracle + Tables | verified | cf6fcbf | [checks and sc09c-ref-adjacent](013-sc09c.md) |
| SC09C.02 | fused adjacent | Coordinator | SC09 + SC10B | Oracle + Tables | verified | cf6fcbf | [checks and sc09c-fused-adjacent](013-sc09c.md) |
| SC09C.03 | reference pressure | Coordinator | SC09 + SC10B | Oracle + Tables | verified | cf6fcbf | [checks and sc09c-ref-pressure](013-sc09c.md) |
| SC09C.04 | fused pressure | Coordinator | SC09 + SC10B | Oracle + Tables | verified | cf6fcbf | [checks and sc09c-fused-pressure](013-sc09c.md) |
| SC10D.01 | reference | Coordinator | SC10B | Storage + Benchmarks | verified | 41d5bf4 | [checks and sc10d-ref](014-sc10d.md) |
| SC10D.02 | default | Coordinator | SC10B | Storage + Benchmarks | verified | 41d5bf4 | [checks and sc10d-default](014-sc10d.md) |
| SC10D.03 | with_claim | Coordinator | SC10B | Storage + Benchmarks | verified | 41d5bf4 | [checks and sc10d-with_claim](014-sc10d.md) |
| SC10D.04 | prepared | Coordinator | SC10B | Storage + Benchmarks | verified | 41d5bf4 | [checks and sc10d-prepared](014-sc10d.md) |
| SC11.01 | reference | Equality | SC10B | Benchmarks + Coordinator | verified | 57142f6 | [checks and sc11-ref](015-sc11.md) |
| SC11.02 | default | Equality | SC10B | Benchmarks + Coordinator | verified | 57142f6 | [checks and sc11-default](015-sc11.md) |
| SC11.03 | with_claim | Equality | SC10B | Benchmarks + Coordinator | verified | 57142f6 | [checks and sc11-with_claim](015-sc11.md) |
| SC11.04 | eq_split | Equality | SC10B | Benchmarks + Coordinator | verified | 57142f6 | [checks and sc11-eq_split](015-sc11.md) |
| SC11.05 | eq_stream | Equality | SC10B | Benchmarks + Coordinator | verified | 57142f6 | [checks and sc11-eq_stream](015-sc11.md) |
| SC12.01 | reference | Storage | SC10B | Equality + Coordinator | verified | 509626b | [checks and sc12-ref](016-sc12.md) |
| SC12.02 | default | Storage | SC10B | Equality + Coordinator | verified | 509626b | [checks and sc12-default](016-sc12.md) |
| SC12.03 | packed | Storage | SC10B | Equality + Coordinator | verified | 509626b | [checks and sc12-packed](016-sc12.md) |
| SC12.04 | delay2 | Storage | SC10B | Equality + Coordinator | verified | 509626b | [checks and sc12-delay2](016-sc12.md) |
| SC12.05 | delay4 | Storage | SC10B | Equality + Coordinator | verified | 509626b | [checks and sc12-delay4](016-sc12.md) |
| SC12.06 | stream | Storage | SC10B | Equality + Coordinator | verified | 509626b | [checks and sc12-stream](016-sc12.md) |
| SC13.01 | reference | Batch | SC10B | Storage + Coordinator | verified | bee1025 | [checks and sc13-ref](017-sc13.md) |
| SC13.02 | batch | Batch | SC10B | Storage + Coordinator | verified | bee1025 | [checks and sc13-batch](017-sc13.md) |
| SC13.03 | factored_batch | Batch | SC10B | Storage + Coordinator | verified | bee1025 | [checks and sc13-factored_batch](017-sc13.md) |
| SC15.01 | reference | Workers | SC10B | Products + Coordinator | verified | d5a4150 | [checks and sc15-ref](018-sc15.md) |
| SC15.02 | default | Workers | SC10B | Products + Coordinator | verified | d5a4150 | [checks and sc15-default](018-sc15.md) |
| SC15.03 | workers2 | Workers | SC10B | Products + Coordinator | verified | d5a4150 | [checks and sc15-workers2](018-sc15.md) |
| SC15.04 | workers4 | Workers | SC10B | Products + Coordinator | verified | d5a4150 | [checks and sc15-workers4](018-sc15.md) |
| SC15.05 | workers8 | Workers | SC10B | Products + Coordinator | verified | d5a4150 | [checks and sc15-workers8](018-sc15.md) |
| SC15.06 | fine4 | Workers | SC10B | Products + Coordinator | verified | d5a4150 | [checks and sc15-fine4](018-sc15.md) |
| SC15.07 | coarse4 | Workers | SC10B | Products + Coordinator | verified | d5a4150 | [checks and sc15-coarse4](018-sc15.md) |
| SC15.08 | prepared | Workers | SC10B | Products + Coordinator | verified | d5a4150 | [checks and sc15-prepared](018-sc15.md) |
| SC15.09 | prepared2 | Workers | SC10B | Products + Coordinator | verified | d5a4150 | [checks and sc15-prepared2](018-sc15.md) |
| SC15.10 | prepared4 | Workers | SC10B | Products + Coordinator | verified | d5a4150 | [checks and sc15-prepared4](018-sc15.md) |
| SC15.11 | prepared8 | Workers | SC10B | Products + Coordinator | verified | d5a4150 | [checks and sc15-prepared8](018-sc15.md) |
| SC14.01 | reference | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-ref](019-sc14.md) |
| SC14.02 | default | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-default](019-sc14.md) |
| SC14.03 | with_claim | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-with_claim](019-sc14.md) |
| SC14.04 | prepared | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-prepared](019-sc14.md) |
| SC14.05 | scalar | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-scalar](019-sc14.md) |
| SC14.06 | deferred | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-deferred](019-sc14.md) |
| SC14.07 | simd | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-simd](019-sc14.md) |
| SC14.08 | scalar_hint | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-scalar_hint](019-sc14.md) |
| SC14.09 | deferred_hint | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-deferred_hint](019-sc14.md) |
| SC14.10 | simd_hint | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-simd_hint](019-sc14.md) |
| SC14.11 | scalar_prepare | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-scalar_prepare](019-sc14.md) |
| SC14.12 | deferred_prepare | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-deferred_prepare](019-sc14.md) |
| SC14.13 | simd_prepare | Products | SC10B | Storage + Coordinator | verified | 4f7e45e | [checks and sc14-simd_prepare](019-sc14.md) |
| SC16.01 | Rust fold_ext | Device | SC01 | Products + Coordinator | verified | eb8f4d3 | [checks and trials](020-sc16.md) |
| SC16.02 | 32-bit limbs full | Device | SC01 | Products + Coordinator | verified | eb8f4d3 | [checks and trials](020-sc16.md) |
| SC16.03 | 32-bit limbs resident | Device | SC01 | Products + Coordinator | verified | eb8f4d3 | [checks and trials](020-sc16.md) |
| SC16.04 | 64-bit words full | Device | SC01 | Products + Coordinator | verified | eb8f4d3 | [checks and trials](020-sc16.md) |
| SC16.05 | 64-bit words resident | Device | SC01 | Products + Coordinator | verified | eb8f4d3 | [checks and trials](020-sc16.md) |
| SC16.06 | setup and pipeline timings | Device | SC01 | Products + Coordinator | verified | eb8f4d3 | [checks and trials](020-sc16.md) |
| SC16.07 | host, device and high-bit vectors | Device | SC01 | Products + Coordinator | verified | eb8f4d3 | [checks and trials](020-sc16.md) |
| SC17.01 | sweep | Coordinator | SC10B | Storage + Benchmarks | verified | a38e594 | [checks and sc17-forward](021-sc17.md) |
| SC17.02 | sweep_rev | Coordinator | SC10B | Storage + Benchmarks | verified | a38e594 | [checks and sc17-reverse](021-sc17.md) |
| SC17.03 | sweep larger sizes | Coordinator | SC10B | Storage + Benchmarks | verified | a38e594 | [checks and sc17b-forward](021-sc17.md) |
| SC17.04 | sweep_rev larger sizes | Coordinator | SC10B | Storage + Benchmarks | verified | a38e594 | [checks and sc17b-reverse](021-sc17.md) |
| SC18.01 | reference | Coordinator | SC10D + SC14 | Storage + Benchmarks | verified | 6862921 | [checks and sc18-ref](022-sc18.md) |
| SC18.02 | default | Coordinator | SC10D + SC14 | Storage + Benchmarks | verified | 6862921 | [checks and sc18-default](022-sc18.md) |
| SC18.03 | prepared | Coordinator | SC10D + SC14 | Storage + Benchmarks | verified | 6862921 | [checks and sc18-prepared](022-sc18.md) |
| SC18.04 | sel | Coordinator | SC10D + SC14 | Storage + Benchmarks | verified | 6862921 | [checks and sc18-sel](022-sc18.md) |
| SC18.05 | sel_scalar | Coordinator | SC10D + SC14 | Storage + Benchmarks | verified | 6862921 | [checks and sc18-sel_scalar](022-sc18.md) |
| SC18.06 | sel_stream | Coordinator | SC10D + SC14 | Storage + Benchmarks | verified | 6862921 | [checks and sc18-sel_stream](022-sc18.md) |
| SC18.07 | sel_split | Coordinator | SC10D + SC14 | Storage + Benchmarks | verified | 6862921 | [checks and sc18-sel_split](022-sc18.md) |
| SC18.08 | sel_simd | Coordinator | SC10D + SC14 | Storage + Benchmarks | verified | 6862921 | [checks and sc18-sel_simd](022-sc18.md) |
| SC18.09 | sel_dense | Coordinator | SC10D + SC14 | Storage + Benchmarks | verified | 6862921 | [checks and sc18-sel_dense](022-sc18.md) |
| SC18.10 | sel_compact | Coordinator | SC10D + SC14 | Storage + Benchmarks | verified | 6862921 | [checks and sc18-sel_compact](022-sc18.md) |
| SC18B.01 | reference | Storage | SC13 + SC14 | Products + Coordinator | verified | 3be0438 | [checks and sc18b-ref](023-sc18b.md) |
| SC18B.02 | batch | Storage | SC13 + SC14 | Products + Coordinator | verified | 3be0438 | [checks and sc18b-batch](023-sc18b.md) |
| SC18B.03 | factored_batch | Storage | SC13 + SC14 | Products + Coordinator | verified | 3be0438 | [checks and sc18b-factored_batch](023-sc18b.md) |
| SC18B.04 | dots | Storage | SC13 + SC14 | Products + Coordinator | verified | 3be0438 | [checks and sc18b-dots](023-sc18b.md) |
| SC18C.01 | reference | Products | SC10B + SC14 | Storage + Coordinator | verified | 37750e8 | [checks and sc18c-ref](024-sc18c.md) |
| SC18C.02 | default | Products | SC10B + SC14 | Storage + Coordinator | verified | 37750e8 | [checks and sc18c-default](024-sc18c.md) |
| SC18C.03 | forms_materialize | Products | SC10B + SC14 | Storage + Coordinator | verified | 37750e8 | [checks and sc18c-forms_materialize](024-sc18c.md) |
| SC18C.04 | forms_recompute | Products | SC10B + SC14 | Storage + Coordinator | verified | 37750e8 | [checks and sc18c-forms_recompute](024-sc18c.md) |
| SC19.01 | ABBA and BAAB order reversal | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.02 | default versus default | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.03 | reference versus default | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.04 | reference versus prepared | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.05 | default versus prepared | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.06 | 2 workers | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.07 | 4 workers | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.08 | 8 workers | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.09 | typed scalar | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.10 | deferred reduction | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.11 | paired product | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.12 | grouped selector | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.13 | packed | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.14 | delay 2 | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.15 | delay 4 | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.16 | streaming | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC19.17 | raw duration and iteration audit | Storage | SC10D + SC12 + SC14 + SC18 | Benchmarks + Coordinator | verified | 69d5b50 | [checks and trials](025-sc19.md) |
| SC20.01 | reference | Products | SC10D + SC11 + SC18C | Benchmarks + Coordinator | verified | 72024db | [checks and sc20-ref](026-sc20.md) |
| SC20.02 | default | Products | SC10D + SC11 + SC18C | Benchmarks + Coordinator | verified | 72024db | [checks and sc20-default](026-sc20.md) |
| SC20.03 | prepared | Products | SC10D + SC11 + SC18C | Benchmarks + Coordinator | verified | 72024db | [checks and sc20-prepared](026-sc20.md) |
| SC20.04 | eq_split | Products | SC10D + SC11 + SC18C | Benchmarks + Coordinator | verified | 72024db | [checks and sc20-eq_split](026-sc20.md) |
| SC20.05 | eq_stream | Products | SC10D + SC11 + SC18C | Benchmarks + Coordinator | verified | 72024db | [checks and sc20-eq_stream](026-sc20.md) |
| SC20.06 | forms_materialize | Products | SC10D + SC11 + SC18C | Benchmarks + Coordinator | verified | 72024db | [checks and sc20-forms_materialize](026-sc20.md) |
| SC20.07 | forms_recompute | Products | SC10D + SC11 + SC18C | Benchmarks + Coordinator | verified | 72024db | [checks and sc20-forms_recompute](026-sc20.md) |
| SC20.08 | eq_split_prepare | Products | SC10D + SC11 + SC18C | Benchmarks + Coordinator | verified | 72024db | [checks and sc20-eq_split_prepare](026-sc20.md) |
| SC20.09 | eq_stream_prepare | Products | SC10D + SC11 + SC18C | Benchmarks + Coordinator | verified | 72024db | [checks and sc20-eq_stream_prepare](026-sc20.md) |
| SC20.10 | forms_materialize_prepare | Products | SC10D + SC11 + SC18C | Benchmarks + Coordinator | verified | 72024db | [checks and sc20-forms_materialize_prepare](026-sc20.md) |
| SC20.11 | forms_recompute_prepare | Products | SC10D + SC11 + SC18C | Benchmarks + Coordinator | verified | 72024db | [checks and sc20-forms_recompute_prepare](026-sc20.md) |
| SC21.01 | reference | Storage | SC12 + SC18 | Products + Coordinator | verified | fc009bd | [checks and sc21-ref](027-sc21.md) |
| SC21.02 | prepared | Storage | SC12 + SC18 | Products + Coordinator | verified | fc009bd | [checks and sc21-prepared](027-sc21.md) |
| SC21.03 | sel_split | Storage | SC12 + SC18 | Products + Coordinator | verified | fc009bd | [checks and sc21-sel_split](027-sc21.md) |
| SC21.04 | sel_packed | Storage | SC12 + SC18 | Products + Coordinator | verified | fc009bd | [checks and sc21-sel_packed](027-sc21.md) |
| SC22.01 | reference | Storage | SC05 + SC14 | Benchmarks + Coordinator | verified | 499953a | [checks and sc22-ref](028-sc22.md) |
| SC22.02 | default | Storage | SC05 + SC14 | Benchmarks + Coordinator | verified | 499953a | [checks and sc22-default](028-sc22.md) |
| SC22.03 | with_claim | Storage | SC05 + SC14 | Benchmarks + Coordinator | verified | 499953a | [checks and sc22-with_claim](028-sc22.md) |
| SC22.04 | prepared | Storage | SC05 + SC14 | Benchmarks + Coordinator | verified | 499953a | [checks and sc22-prepared](028-sc22.md) |
| SC22.05 | monomial_iter | Storage | SC05 + SC14 | Benchmarks + Coordinator | verified | 499953a | [checks and sc22-monomial_iter](028-sc22.md) |
| SC22.06 | monomial_balanced | Storage | SC05 + SC14 | Benchmarks + Coordinator | verified | 499953a | [checks and sc22-monomial_balanced](028-sc22.md) |
| SC22.07 | monomial_interp | Storage | SC05 + SC14 | Benchmarks + Coordinator | verified | 499953a | [checks and sc22-monomial_interp](028-sc22.md) |
| SC23.01 | grid | Coordinator | SC07 + SC10D + SC14 + SC15 | Benchmarks + Products | verified | 7c65646 | [checks and sc23-forward](029-sc23.md) |
| SC23.02 | grid_rev | Coordinator | SC07 + SC10D + SC14 + SC15 | Benchmarks + Products | verified | 7c65646 | [checks and sc23-reverse](029-sc23.md) |
| SC24.01 | previous | Coordinator | SC14 + SC19 + SC23 | Storage + Benchmarks | verified | c6e20dd | [checks and sc24-ref](030-sc24.md) |
| SC24.02 | selected | Coordinator | SC14 + SC19 + SC23 | Storage + Benchmarks | verified | c6e20dd | [checks and sc24-selected](030-sc24.md) |
| SC25.01 | full callback order | Coordinator + Products + Storage | SC24 | Peers | passed | 5aa72dc | [checks](031-sc25.md) |
| SC25.02 | compressed callback order | Coordinator + Products + Storage | SC24 | Peers | passed | 5aa72dc | [checks](031-sc25.md) |
| SC25.03 | opening mismatch and unused inputs | Coordinator + Products + Storage | SC24 | Peers | passed | 5aa72dc | [checks](031-sc25.md) |
| SC25.04 | callback failures | Coordinator + Products + Storage | SC24 | Peers | passed | 5aa72dc | [checks](031-sc25.md) |
| SC25.05 | zero rounds | Coordinator + Products + Storage | SC24 | Peers | passed | 5aa72dc | [checks](031-sc25.md) |
| SC25.06 | generated dense and structured checks | Coordinator + Products + Storage | SC24 | Peers | passed | 5aa72dc | [checks](031-sc25.md) |
| SC25.07 | alias capacity and fold byte estimator | Coordinator + Products + Storage | SC24 | Peers | passed | 5aa72dc | [checks](031-sc25.md) |
| SC25.08 | stream and packed zero prefix | Coordinator + Products + Storage | SC24 | Peers | passed | 5aa72dc | [checks](031-sc25.md) |
| SC25.09 | formal expansion boundary | Coordinator + Products + Storage | SC24 | Peers | passed | 5aa72dc | [checks](031-sc25.md) |
| SC25.10 | maximum degree worker ranges | Coordinator + Products + Storage | SC24 | Peers | passed | 5aa72dc | [checks](031-sc25.md) |
| SC25.11 | selector example and memory guide | Coordinator + Products + Storage | SC24 | Peers | passed | 5aa72dc | [checks](031-sc25.md) |
| SC26.01 | reference | Products | SC18 + SC21 | Benchmarks + Coordinator | verified | 996a88d | [checks and sc26-ref](032-sc26.md) |
| SC26.02 | prepared | Products | SC18 + SC21 | Benchmarks + Coordinator | verified | 996a88d | [checks and sc26-prepared](032-sc26.md) |
| SC26.03 | sel_split | Products | SC18 + SC21 | Benchmarks + Coordinator | verified | 996a88d | [checks and sc26-sel_split](032-sc26.md) |
| SC26.04 | sel_simd | Products | SC18 + SC21 | Benchmarks + Coordinator | verified | 996a88d | [checks and sc26-sel_simd](032-sc26.md) |
| SC26.05 | sel_packed | Products | SC18 + SC21 | Benchmarks + Coordinator | verified | 996a88d | [checks and sc26-sel_packed](032-sc26.md) |
| SC26.06 | sel_blocks | Products | SC18 + SC21 | Benchmarks + Coordinator | verified | 996a88d | [checks and sc26-sel_blocks](032-sc26.md) |
| SC26.07 | sel_blocks_simd | Products | SC18 + SC21 | Benchmarks + Coordinator | verified | 996a88d | [checks and sc26-sel_blocks_simd](032-sc26.md) |
| SC26.08 | sel_masks3 | Products | SC18 + SC21 | Benchmarks + Coordinator | verified | 996a88d | [checks and sc26-sel_masks3](032-sc26.md) |
| SC26.09 | sel_masks4 | Products | SC18 + SC21 | Benchmarks + Coordinator | verified | 996a88d | [checks and sc26-sel_masks4](032-sc26.md) |
| SC27.01 | partscan1 | Storage | SC14 + SC15 + SC23 | Benchmarks + Coordinator | verified | 2d7a89e | [checks and sc27-ref](033-sc27.md) |
| SC27.02 | partscan2 | Storage | SC14 + SC15 + SC23 | Benchmarks + Coordinator | verified | 2d7a89e | [checks and sc27-partscan2](033-sc27.md) |
| SC27.03 | partscan4 | Storage | SC14 + SC15 + SC23 | Benchmarks + Coordinator | verified | 2d7a89e | [checks and sc27-partscan4](033-sc27.md) |
| SC27.04 | partscan8 | Storage | SC14 + SC15 + SC23 | Benchmarks + Coordinator | verified | 2d7a89e | [checks and sc27-partscan8](033-sc27.md) |
| SC27.05 | partscan4_fine | Storage | SC14 + SC15 + SC23 | Benchmarks + Coordinator | verified | 2d7a89e | [checks and sc27-partscan4_fine](033-sc27.md) |
| SC27.06 | partscan4_coarse | Storage | SC14 + SC15 + SC23 | Benchmarks + Coordinator | verified | 2d7a89e | [checks and sc27-partscan4_coarse](033-sc27.md) |
| SC28.01 | reference | Coordinator | SC13 + SC18B + SC24 | Storage + Benchmarks | verified | c04d605 | [checks and sc28-ref](034-sc28.md) |
| SC28.02 | direct_sum | Coordinator | SC13 + SC18B + SC24 | Storage + Benchmarks | verified | c04d605 | [checks and sc28-direct_sum](034-sc28.md) |
| SC28.03 | serial | Coordinator | SC13 + SC18B + SC24 | Storage + Benchmarks | verified | c04d605 | [checks and sc28-serial](034-sc28.md) |
| SC28.04 | serial_direct_sum | Coordinator | SC13 + SC18B + SC24 | Storage + Benchmarks | verified | c04d605 | [checks and sc28-serial_direct_sum](034-sc28.md) |
| SC28.05 | batch | Coordinator | SC13 + SC18B + SC24 | Storage + Benchmarks | verified | c04d605 | [checks and sc28-batch](034-sc28.md) |
| SC28.06 | batch_direct_sum | Coordinator | SC13 + SC18B + SC24 | Storage + Benchmarks | verified | c04d605 | [checks and sc28-batch_direct_sum](034-sc28.md) |
| SC28.07 | factored_batch | Coordinator | SC13 + SC18B + SC24 | Storage + Benchmarks | verified | c04d605 | [checks and sc28-factored_batch](034-sc28.md) |
| SC28.08 | factored_batch_direct_sum | Coordinator | SC13 + SC18B + SC24 | Storage + Benchmarks | verified | c04d605 | [checks and sc28-factored_batch_direct_sum](034-sc28.md) |
| SC28.09 | dots | Coordinator | SC13 + SC18B + SC24 | Storage + Benchmarks | verified | c04d605 | [checks and sc28-dots](034-sc28.md) |
| SC28.10 | dots_direct_sum | Coordinator | SC13 + SC18B + SC24 | Storage + Benchmarks | verified | c04d605 | [checks and sc28-dots_direct_sum](034-sc28.md) |
| SC29.01 | reference | Storage | SC24 + SC26 + SC27 | Benchmarks + Products + Coordinator | verified | cbf6e5f | [checks and sc29-ref](035-sc29.md) |
| SC29.02 | default | Storage | SC24 + SC26 + SC27 | Benchmarks + Products + Coordinator | verified | cbf6e5f | [checks and sc29-default](035-sc29.md) |
| SC29.03 | prepared | Storage | SC24 + SC26 + SC27 | Benchmarks + Products + Coordinator | verified | cbf6e5f | [checks and sc29-prepared](035-sc29.md) |
| SC29.04 | scale_simd | Storage | SC24 + SC26 + SC27 | Benchmarks + Products + Coordinator | verified | cbf6e5f | [checks and sc29-scale_simd](035-sc29.md) |
| SC29.05 | scale_threads4 | Storage | SC24 + SC26 + SC27 | Benchmarks + Products + Coordinator | verified | cbf6e5f | [checks and sc29-scale_threads4](035-sc29.md) |
| SC29.06 | scale_threads8 | Storage | SC24 + SC26 + SC27 | Benchmarks + Products + Coordinator | verified | cbf6e5f | [checks and sc29-scale_threads8](035-sc29.md) |
| SC29.07 | scale_generic4 | Storage | SC24 + SC26 + SC27 | Benchmarks + Products + Coordinator | verified | cbf6e5f | [checks and sc29-scale_generic4](035-sc29.md) |
| SC30.01 | product 8 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.02 | product 8 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.03 | product 8 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.04 | product 8 simd | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.05 | mixed 8 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.06 | mixed 8 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.07 | mixed 8 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.08 | mixed 8 simd | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.09 | degree8 8 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.10 | degree8 8 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.11 | degree8 8 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.12 | degree8 8 monomial | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.13 | mixed10 8 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.14 | mixed10 8 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.15 | mixed10 8 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.16 | mixed10 8 selector | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.17 | mixed10 8 selector_blocks | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.18 | mixed10 8 packed_selector | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.19 | mixed10 8 packed | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.20 | mixed10 8 delay2 | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.21 | mixed10 8 delay4 | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.22 | mixed10 8 stream | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.23 | product 16 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.24 | product 16 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.25 | product 16 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.26 | product 16 simd | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.27 | mixed 16 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.28 | mixed 16 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.29 | mixed 16 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.30 | mixed 16 simd | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.31 | degree8 16 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.32 | degree8 16 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.33 | degree8 16 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.34 | degree8 16 monomial | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.35 | mixed10 16 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.36 | mixed10 16 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.37 | mixed10 16 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.38 | mixed10 16 selector | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.39 | mixed10 16 selector_blocks | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.40 | mixed10 16 packed_selector | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.41 | mixed10 16 packed | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.42 | mixed10 16 delay2 | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.43 | mixed10 16 delay4 | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.44 | mixed10 16 stream | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.45 | product 18 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.46 | product 18 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.47 | product 18 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.48 | product 18 simd | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.49 | mixed 18 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.50 | mixed 18 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.51 | mixed 18 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.52 | mixed 18 simd | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.53 | degree8 18 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.54 | degree8 18 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.55 | degree8 18 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.56 | degree8 18 monomial | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.57 | mixed10 18 reference | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.58 | mixed10 18 default | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.59 | mixed10 18 prepared | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.60 | mixed10 18 selector | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.61 | mixed10 18 selector_blocks | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.62 | mixed10 18 packed_selector | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.63 | mixed10 18 packed | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.64 | mixed10 18 delay2 | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.65 | mixed10 18 delay4 | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC30.66 | mixed10 18 stream | Storage | SC29 | Benchmarks + Coordinator | passed | 440d38b | [both runs](036-sc30.md) |
| SC31.01 | cubic 8 cpu | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.02 | cubic 8 metal32 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.03 | cubic 8 metal64 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.04 | cubic 8 restart | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.05 | cubic 12 cpu | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.06 | cubic 12 metal32 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.07 | cubic 12 metal64 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.08 | cubic 12 restart | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.09 | cubic 16 cpu | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.10 | cubic 16 metal32 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.11 | cubic 16 metal64 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.12 | cubic 16 restart | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.13 | cubic 18 cpu | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.14 | cubic 18 metal32 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.15 | cubic 18 metal64 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.16 | cubic 18 restart | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.17 | product 8 cpu | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.18 | product 8 metal32 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.19 | product 8 metal64 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.20 | product 8 restart | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.21 | product 12 cpu | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.22 | product 12 metal32 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.23 | product 12 metal64 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.24 | product 12 restart | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.25 | product 16 cpu | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.26 | product 16 metal32 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.27 | product 16 metal64 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.28 | product 16 restart | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.29 | product 18 cpu | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.30 | product 18 metal32 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.31 | product 18 metal64 | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC31.32 | product 18 restart | Storage + Products | SC16 + SC29 | Benchmarks + Coordinator | verified | 886791e | [both directions](037-sc31.md) |
| SC32.01 | reference | Coordinator | SC10D + SC24 | Storage + Benchmarks | verified | eb97bb3 | [checks and sc32-ref](038-sc32.md) |
| SC32.02 | default | Coordinator | SC10D + SC24 | Storage + Benchmarks | verified | eb97bb3 | [checks and sc32-default](038-sc32.md) |
| SC32.03 | with_claim | Coordinator | SC10D + SC24 | Storage + Benchmarks | verified | eb97bb3 | [checks and sc32-with_claim](038-sc32.md) |
| SC32.04 | prepared | Coordinator | SC10D + SC24 | Storage + Benchmarks | verified | eb97bb3 | [checks and sc32-prepared](038-sc32.md) |
| SC33.01 | reference | Storage + Benchmarks | SC26 + SC27 + SC29 | Products + Coordinator | verified | 8b4bbc7 | [checks and sc33-ref](039-sc33.md) |
| SC33.02 | prepared | Storage + Benchmarks | SC26 + SC27 + SC29 | Products + Coordinator | verified | 8b4bbc7 | [checks and sc33-prepared](039-sc33.md) |
| SC33.03 | scale_simd | Storage + Benchmarks | SC26 + SC27 + SC29 | Products + Coordinator | verified | 8b4bbc7 | [checks and sc33-scale_simd](039-sc33.md) |
| SC33.04 | scale_threads4 | Storage + Benchmarks | SC26 + SC27 + SC29 | Products + Coordinator | verified | 8b4bbc7 | [checks and sc33-scale_threads4](039-sc33.md) |
| SC33.05 | scale_threads8 | Storage + Benchmarks | SC26 + SC27 + SC29 | Products + Coordinator | verified | 8b4bbc7 | [checks and sc33-scale_threads8](039-sc33.md) |
| SC33.06 | scale_masks3 | Storage + Benchmarks | SC26 + SC27 + SC29 | Products + Coordinator | verified | 8b4bbc7 | [checks and sc33-scale_masks3](039-sc33.md) |
| SC33.07 | scale_masks4 | Storage + Benchmarks | SC26 + SC27 + SC29 | Products + Coordinator | verified | 8b4bbc7 | [checks and sc33-scale_masks4](039-sc33.md) |
| SC33.08 | scale_masks3_threads4 | Storage + Benchmarks | SC26 + SC27 + SC29 | Products + Coordinator | verified | 8b4bbc7 | [checks and sc33-scale_masks3_threads4](039-sc33.md) |
| SC33.09 | scale_masks3_threads8 | Storage + Benchmarks | SC26 + SC27 + SC29 | Products + Coordinator | verified | 8b4bbc7 | [checks and sc33-scale_masks3_threads8](039-sc33.md) |
| SC33.10 | scale_masks4_threads4 | Storage + Benchmarks | SC26 + SC27 + SC29 | Products + Coordinator | verified | 8b4bbc7 | [checks and sc33-scale_masks4_threads4](039-sc33.md) |
| SC33.11 | scale_masks4_threads8 | Storage + Benchmarks | SC26 + SC27 + SC29 | Products + Coordinator | verified | 8b4bbc7 | [checks and sc33-scale_masks4_threads8](039-sc33.md) |
| SC34.01 | worker_grid | Storage + Benchmarks | SC33 | Products + Coordinator | verified | e6b3978 | [checks and sc34-forward](040-sc34.md) |
| SC34.02 | worker_grid_rev | Storage + Benchmarks | SC33 | Products + Coordinator | verified | e6b3978 | [checks and sc34-reverse](040-sc34.md) |
| SC35.01 | confirm_grid | Storage + Benchmarks | SC34 | Products + Coordinator | verified | bc4ca11 | [checks and sc35-forward](041-sc35.md) |
| SC35.02 | confirm_grid_rev | Storage + Benchmarks | SC34 | Products + Coordinator | verified | bc4ca11 | [checks and sc35-reverse](041-sc35.md) |
| SC35.03 | confirm_grid | Storage + Benchmarks | SC34 | Products + Coordinator | verified | bc4ca11 | [checks and sc35-full-forward](041-sc35.md) |
| SC35.04 | confirm_grid_rev | Storage + Benchmarks | SC34 | Products + Coordinator | verified | bc4ca11 | [checks and sc35-full-reverse](041-sc35.md) |
| SC36.01 | Local full and compressed delivery | Coordinator + implementation team | SC35 | Independent cross-review | verified | ba1b436 | [Evidence](042-sc36.md) |
| SC36.02 | Invalid benchmark selection and output roots | Coordinator + implementation team | SC35 | Independent cross-review | verified | 84c2879 | [Evidence](042-sc36.md) |
| SC36.03 | Cargo native target and GPU pipeline verification | Coordinator + implementation team | SC35 | Independent cross-review | verified | 84c2879 | [Evidence](042-sc36.md) |
| SC37.01 | Dense factorial, 1,008 rows | Coordinator + implementation team | SC36 | Independent cross-review | verified | ba3a7eb | [Evidence](043-sc37.md) |
| SC37.02 | Reachability, 3 rows | Coordinator + implementation team | SC36 | Independent cross-review | verified | ba3a7eb | [Evidence](043-sc37.md) |
| SC37.03 | Structured comparisons, 108 rows | Coordinator + implementation team | SC36 | Independent cross-review | verified | ba3a7eb | [Evidence](043-sc37.md) |
| SC37.04 | Serial requested heap, 96 rows twice | Coordinator + implementation team | SC36 | Independent cross-review | verified | 6d0c09f | [Evidence](043-sc37.md) |
| SC38.01 | Unreachable depth 0, 4 and 9 controls | Coordinator + implementation team | SC37 | Independent cross-review | verified | 593c8e2 | [Evidence](044-sc38.md) |
| SC38.02 | Generated transcript oracle | Coordinator + implementation team | SC37 | Independent cross-review | verified | 593c8e2 | [Evidence](044-sc38.md) |
| SC38.03 | Structured oracle and invalid dead gates | Coordinator + implementation team | SC37 | Independent cross-review | verified | 593c8e2 | [Evidence](044-sc38.md) |
| SC39.01 | Binary64 squares | Coordinator + implementation team | SC38 | Independent cross-review | verified | f2c9903 | [Evidence](045-sc39.md) |
| SC39.02 | F2 squares | Coordinator + implementation team | SC38 | Independent cross-review | verified | f2c9903 | [Evidence](045-sc39.md) |
| SC39.03 | Quadratic128 squares | Coordinator + implementation team | SC38 | Independent cross-review | verified | f2c9903 | [Evidence](045-sc39.md) |
| SC40.01 | Offset mixed cubic | Coordinator + implementation team | SC39 | Independent cross-review | verified | 8731da9 | [Evidence](046-sc40.md) |
| SC40.02 | Scaled base cubic | Coordinator + implementation team | SC39 | Independent cross-review | verified | 8731da9 | [Evidence](046-sc40.md) |
| SC40.03 | Scaled and shifted square and product | Coordinator + implementation team | SC39 | Independent cross-review | verified | 8731da9 | [Evidence](046-sc40.md) |
| SC40.04 | Extension cubic with offset | Coordinator + implementation team | SC39 | Independent cross-review | verified | 8731da9 | [Evidence](046-sc40.md) |
| SC41.01 | Automatic workers 1 and 4 vs typed workers | Coordinator + implementation team | SC40 | Independent cross-review | verified | 8602e79 | [Evidence](047-sc41.md) |
| SC41.02 | Cutoff and uneven range checks | Coordinator + implementation team | SC40 | Independent cross-review | verified | 8602e79 | [Evidence](047-sc41.md) |
| SC41.03 | 13-layout factorial correctness | Coordinator + implementation team | SC40 | Independent cross-review | verified | 8602e79 | [Evidence](047-sc41.md) |
| SC42.01 | Form materialization and recompute control | Coordinator + implementation team | SC41 | Independent cross-review | verified | c90fb8b | [Evidence](048-sc42.md) |
| SC42.02 | Dense and packed prefix caches | Coordinator + implementation team | SC41 | Independent cross-review | verified | c90fb8b | [Evidence](048-sc42.md) |
| SC42.03 | Immediate, penultimate and final-delay controls | Coordinator + implementation team | SC41 | Independent cross-review | verified | c90fb8b | [Evidence](048-sc42.md) |
| SC43.01 | Square without merging | Coordinator + implementation team | SC42 | Independent cross-review | verified | d7dc06b | [Evidence](049-sc43.md) |
| SC43.02 | Merge without square | Coordinator + implementation team | SC42 | Independent cross-review | verified | d965cb6 | [Evidence](049-sc43.md) |
| SC43.03 | Combined squares and merging | Coordinator + implementation team | SC42 | Independent cross-review | verified | 24aac3f | [Evidence](049-sc43.md) |
| SC43.04 | Cancelled and distinct controls | Coordinator + implementation team | SC42 | Independent cross-review | verified | 24aac3f | [Evidence](049-sc43.md) |
| SC44.01 | Handoff only | Coordinator + implementation team | SC43 | Independent cross-review | verified | b5eb66b | [Evidence](050-sc44.md) |
| SC44.02 | Bucket marginals only | Coordinator + implementation team | SC43 | Independent cross-review | verified | de4c6fa | [Evidence](050-sc44.md) |
| SC44.03 | Both reductions | Coordinator + implementation team | SC43 | Independent cross-review | verified | 3c763fc | [Evidence](050-sc44.md) |
| SC44.04 | One and eight packed openings | Coordinator + implementation team | SC43 | Independent cross-review | verified | 3c763fc | [Evidence](050-sc44.md) |
| SC45.01 | 1,119 matched comparisons twice | Coordinator + implementation team | SC44 | Independent cross-review | verified | fe89c8c | [Evidence](051-sc45.md) |
| SC45.02 | 40 isolated factor runs and interactions | Coordinator + implementation team | SC44 | Independent cross-review | verified | fe89c8c | [Evidence](051-sc45.md) |
| SC45.03 | 96 repeated heap cases | Coordinator + implementation team | SC44 | Independent cross-review | verified | fe89c8c | [Evidence](051-sc45.md) |
| SC45.04 | Conditional pending messages | Coordinator + implementation team | SC44 | Independent cross-review | verified | fe89c8c | [Evidence](051-sc45.md) |
| SC46.01 | Scoped and pooled products in both orders | Coordinator + implementation team | SC45 | Independent cross-review | verified | f4d99a5 | [Evidence](052-sc46.md) |
| SC46.02 | Three-base and mixed cubics | Coordinator + implementation team | SC45 | Independent cross-review | verified | f4d99a5 | [Evidence](052-sc46.md) |
| SC46.03 | Scaled and shifted mixed cubics | Coordinator + implementation team | SC45 | Independent cross-review | verified | f4d99a5 | [Evidence](052-sc46.md) |
| SC46.04 | Repeated squares with endpoint sums | Coordinator + implementation team | SC45 | Independent cross-review | verified | f4d99a5 | [Evidence](052-sc46.md) |
| SC46.05 | Full and compressed delivery, 8 through 20 variables | Coordinator + implementation team | SC45 | Independent cross-review | verified | f4d99a5 | [Evidence](052-sc46.md) |
| SC46.06 | Three counts by three cutoffs including serial controls | Coordinator + implementation team | SC45 | Independent cross-review | verified | f4d99a5 | [Evidence](052-sc46.md) |
| SC46.07 | Independent local claim and tail checks | Coordinator + implementation team | SC45 | Independent cross-review | verified | f4d99a5 | [Evidence](052-sc46.md) |
| SC46.08 | Failed launch and early worker shutdown | Coordinator + implementation team | SC45 | Independent cross-review | verified | f4d99a5 | [Evidence](052-sc46.md) |
| SC46.09 | Generic, automatic and filter controls | Coordinator + implementation team | SC45 | Independent cross-review | verified | f4d99a5 | [Evidence](052-sc46.md) |
| SC47.01 | Generic and automatic totals | Coordinator + implementation team | SC46 | Independent cross-review | verified | 39c474b | [Evidence](053-sc47.md) |
| SC47.02 | Supplied generic and automatic claims | Coordinator + implementation team | SC46 | Independent cross-review | verified | 39c474b | [Evidence](053-sc47.md) |
| SC47.03 | Generic and automatic one-pass preparation | Coordinator + implementation team | SC46 | Independent cross-review | verified | 39c474b | [Evidence](053-sc47.md) |
| SC47.04 | Generic four-worker and typed preparation through 20 variables | Coordinator + implementation team | SC46 | Independent cross-review | verified | 39c474b | [Evidence](053-sc47.md) |
| SC47.05 | Reconstruct raw samples and verify filtered statistics | Coordinator + implementation team | SC46 | Independent cross-review | verified | 39c474b | [Evidence](053-sc47.md) |
| SC48.01 | Four workers with minimum 256 against 17 other choices | Coordinator + implementation team | SC47 | Independent cross-review | verified | 0ed2bf8 | [Evidence](054-sc48.md) |
| SC48.02 | Both orders and all 360 worker pairs | Coordinator + implementation team | SC47 | Independent cross-review | verified | 0ed2bf8 | [Evidence](054-sc48.md) |
| SC48.03 | One-scan and multi-scan comparisons | Coordinator + implementation team | SC47 | Independent cross-review | verified | 0ed2bf8 | [Evidence](054-sc48.md) |
| SC48.04 | Four versus eight at fixed minimum including capped controls | Coordinator + implementation team | SC47 | Independent cross-review | verified | 0ed2bf8 | [Evidence](054-sc48.md) |
| SC48.05 | Full proof checks and raw traversal audit | Coordinator + implementation team | SC47 | Independent cross-review | verified | 0ed2bf8 | [Evidence](054-sc48.md) |
| SC49.01 | copies at both widths, reference and ordinary | Coordinator + implementation team | SC48 | Independent cross-review | verified | c7e2fac | [Evidence](055-sc49.md) |
| SC49.02 | reversed at both widths, reference and ordinary | Coordinator + implementation team | SC48 | Independent cross-review | verified | c7e2fac | [Evidence](055-sc49.md) |
| SC49.03 | shared at both widths, reference and ordinary | Coordinator + implementation team | SC48 | Independent cross-review | verified | c7e2fac | [Evidence](055-sc49.md) |
| SC49.04 | grid at both widths, reference and ordinary | Coordinator + implementation team | SC48 | Independent cross-review | verified | c7e2fac | [Evidence](055-sc49.md) |
| SC49.05 | cancel at both widths, reference and ordinary | Coordinator + implementation team | SC48 | Independent cross-review | verified | c7e2fac | [Evidence](055-sc49.md) |
| SC49.06 | powers at both widths, reference and ordinary | Coordinator + implementation team | SC48 | Independent cross-review | verified | c7e2fac | [Evidence](055-sc49.md) |
| SC49.07 | affine at both widths, reference and ordinary | Coordinator + implementation team | SC48 | Independent cross-review | verified | c7e2fac | [Evidence](055-sc49.md) |
| SC49.08 | chain at both widths, reference and ordinary | Coordinator + implementation team | SC48 | Independent cross-review | verified | c7e2fac | [Evidence](055-sc49.md) |
| SC49.09 | diamonds at both widths, reference and ordinary | Coordinator + implementation team | SC48 | Independent cross-review | verified | c7e2fac | [Evidence](055-sc49.md) |
| SC49.10 | distinct at both widths, reference and ordinary | Coordinator + implementation team | SC48 | Independent cross-review | verified | c7e2fac | [Evidence](055-sc49.md) |
| SC50.01 | 000 · dense control | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.02 | 001 · CSE | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.03 | 002 · commute | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.04 | 003 · CSE + commute | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.05 | 004 · factor | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.06 | 005 · CSE + factor | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.07 | 006 · commute + factor | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.08 | 007 · CSE + commute + factor | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.09 | 008 · simplify | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.10 | 009 · CSE + simplify | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.11 | 010 · commute + simplify | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.12 | 011 · CSE + commute + simplify | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.13 | 012 · factor + simplify | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.14 | 013 · CSE + factor + simplify | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.15 | 014 · commute + factor + simplify | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.16 | 015 · CSE + commute + factor + simplify | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.17 | 016 · cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.18 | 017 · CSE + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.19 | 018 · commute + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.20 | 019 · CSE + commute + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.21 | 020 · factor + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.22 | 021 · CSE + factor + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.23 | 022 · commute + factor + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.24 | 023 · CSE + commute + factor + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.25 | 024 · simplify + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.26 | 025 · CSE + simplify + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.27 | 026 · commute + simplify + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.28 | 027 · CSE + commute + simplify + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.29 | 028 · factor + simplify + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.30 | 029 · CSE + factor + simplify + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.31 | 030 · commute + factor + simplify + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC50.32 | 031 · CSE + commute + factor + simplify + cost | Coordinator + implementation team | SC49 | Independent cross-review | verified | 69248d3 | [Evidence](056-sc50.md) |
| SC51.01 | 000 · dense control | Coordinator + implementation team | SC50 | Independent cross-review | verified | 9066c31 | [Evidence](057-sc51.md) |
| SC51.02 | 032 · demand | Coordinator + implementation team | SC50 | Independent cross-review | verified | 9066c31 | [Evidence](057-sc51.md) |
| SC51.03 | 008 · simplify | Coordinator + implementation team | SC50 | Independent cross-review | verified | 9066c31 | [Evidence](057-sc51.md) |
| SC51.04 | 040 · simplify + demand | Coordinator + implementation team | SC50 | Independent cross-review | verified | 9066c31 | [Evidence](057-sc51.md) |
| SC51.05 | 031 · CSE + commute + factor + simplify + cost | Coordinator + implementation team | SC50 | Independent cross-review | verified | 9066c31 | [Evidence](057-sc51.md) |
| SC51.06 | 063 · CSE + commute + factor + simplify + cost + demand | Coordinator + implementation team | SC50 | Independent cross-review | verified | 9066c31 | [Evidence](057-sc51.md) |
| SC52.01 | 000 · dense control | Coordinator + implementation team | SC51 | Independent cross-review | verified | 444bdf2 | [Evidence](058-sc52.md) |
| SC52.02 | 064 · materialize | Coordinator + implementation team | SC51 | Independent cross-review | verified | 444bdf2 | [Evidence](058-sc52.md) |
| SC52.03 | 080 · cost + materialize | Coordinator + implementation team | SC51 | Independent cross-review | verified | 444bdf2 | [Evidence](058-sc52.md) |
| SC52.04 | 031 · CSE + commute + factor + simplify + cost | Coordinator + implementation team | SC51 | Independent cross-review | verified | 444bdf2 | [Evidence](058-sc52.md) |
| SC52.05 | 095 · CSE + commute + factor + simplify + cost + materialize | Coordinator + implementation team | SC51 | Independent cross-review | verified | 444bdf2 | [Evidence](058-sc52.md) |
| SC52.06 | 063 · CSE + commute + factor + simplify + cost + demand | Coordinator + implementation team | SC51 | Independent cross-review | verified | 444bdf2 | [Evidence](058-sc52.md) |
| SC52.07 | 127 · CSE + commute + factor + simplify + cost + demand + materialize | Coordinator + implementation team | SC51 | Independent cross-review | verified | 444bdf2 | [Evidence](058-sc52.md) |
| SC52.08 | Repeat all 160 cells after elevated order sensitivity | Coordinator + implementation team | SC51 | Independent cross-review | verified | 444bdf2 | [Evidence](058-sc52.md) |
| SC53.01 | 000 · dense control · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.02 | 001 · CSE · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.03 | 002 · commute · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.04 | 003 · CSE + commute · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.05 | 004 · factor · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.06 | 005 · CSE + factor · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.07 | 006 · commute + factor · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.08 | 007 · CSE + commute + factor · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.09 | 008 · simplify · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.10 | 009 · CSE + simplify · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.11 | 010 · commute + simplify · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.12 | 011 · CSE + commute + simplify · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.13 | 012 · factor + simplify · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.14 | 013 · CSE + factor + simplify · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.15 | 014 · commute + factor + simplify · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.16 | 015 · CSE + commute + factor + simplify · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.17 | 016 · cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.18 | 017 · CSE + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.19 | 018 · commute + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.20 | 019 · CSE + commute + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.21 | 020 · factor + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.22 | 021 · CSE + factor + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.23 | 022 · commute + factor + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.24 | 023 · CSE + commute + factor + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.25 | 024 · simplify + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.26 | 025 · CSE + simplify + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.27 | 026 · commute + simplify + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.28 | 027 · CSE + commute + simplify + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.29 | 028 · factor + simplify + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.30 | 029 · CSE + factor + simplify + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.31 | 030 · commute + factor + simplify + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.32 | 031 · CSE + commute + factor + simplify + cost · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.33 | 032 · demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.34 | 033 · CSE + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.35 | 034 · commute + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.36 | 035 · CSE + commute + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.37 | 036 · factor + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.38 | 037 · CSE + factor + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.39 | 038 · commute + factor + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.40 | 039 · CSE + commute + factor + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.41 | 040 · simplify + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.42 | 041 · CSE + simplify + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.43 | 042 · commute + simplify + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.44 | 043 · CSE + commute + simplify + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.45 | 044 · factor + simplify + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.46 | 045 · CSE + factor + simplify + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.47 | 046 · commute + factor + simplify + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.48 | 047 · CSE + commute + factor + simplify + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.49 | 048 · cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.50 | 049 · CSE + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.51 | 050 · commute + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.52 | 051 · CSE + commute + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.53 | 052 · factor + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.54 | 053 · CSE + factor + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.55 | 054 · commute + factor + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.56 | 055 · CSE + commute + factor + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.57 | 056 · simplify + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.58 | 057 · CSE + simplify + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.59 | 058 · commute + simplify + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.60 | 059 · CSE + commute + simplify + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.61 | 060 · factor + simplify + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.62 | 061 · CSE + factor + simplify + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.63 | 062 · commute + factor + simplify + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.64 | 063 · CSE + commute + factor + simplify + cost + demand · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.65 | 064 · materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.66 | 065 · CSE + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.67 | 066 · commute + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.68 | 067 · CSE + commute + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.69 | 068 · factor + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.70 | 069 · CSE + factor + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.71 | 070 · commute + factor + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.72 | 071 · CSE + commute + factor + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.73 | 072 · simplify + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.74 | 073 · CSE + simplify + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.75 | 074 · commute + simplify + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.76 | 075 · CSE + commute + simplify + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.77 | 076 · factor + simplify + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.78 | 077 · CSE + factor + simplify + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.79 | 078 · commute + factor + simplify + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.80 | 079 · CSE + commute + factor + simplify + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.81 | 080 · cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.82 | 081 · CSE + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.83 | 082 · commute + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.84 | 083 · CSE + commute + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.85 | 084 · factor + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.86 | 085 · CSE + factor + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.87 | 086 · commute + factor + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.88 | 087 · CSE + commute + factor + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.89 | 088 · simplify + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.90 | 089 · CSE + simplify + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.91 | 090 · commute + simplify + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.92 | 091 · CSE + commute + simplify + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.93 | 092 · factor + simplify + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.94 | 093 · CSE + factor + simplify + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.95 | 094 · commute + factor + simplify + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.96 | 095 · CSE + commute + factor + simplify + cost + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.97 | 096 · demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.98 | 097 · CSE + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.99 | 098 · commute + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.100 | 099 · CSE + commute + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.101 | 100 · factor + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.102 | 101 · CSE + factor + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.103 | 102 · commute + factor + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.104 | 103 · CSE + commute + factor + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.105 | 104 · simplify + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.106 | 105 · CSE + simplify + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.107 | 106 · commute + simplify + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.108 | 107 · CSE + commute + simplify + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.109 | 108 · factor + simplify + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.110 | 109 · CSE + factor + simplify + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.111 | 110 · commute + factor + simplify + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.112 | 111 · CSE + commute + factor + simplify + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.113 | 112 · cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.114 | 113 · CSE + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.115 | 114 · commute + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.116 | 115 · CSE + commute + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.117 | 116 · factor + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.118 | 117 · CSE + factor + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.119 | 118 · commute + factor + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.120 | 119 · CSE + commute + factor + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.121 | 120 · simplify + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.122 | 121 · CSE + simplify + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.123 | 122 · commute + simplify + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.124 | 123 · CSE + commute + simplify + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.125 | 124 · factor + simplify + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.126 | 125 · CSE + factor + simplify + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.127 | 126 · commute + factor + simplify + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC53.128 | 127 · CSE + commute + factor + simplify + cost + demand + materialize · planning, cold, reuse, allocation and repeat | Coordinator + implementation team | SC52 | Independent cross-review | verified | 4f86e61 | [Evidence](059-sc53.md) |
| SC54.01 | 000 · dense control · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.02 | 001 · CSE · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.03 | 002 · commute · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.04 | 003 · CSE + commute · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.05 | 004 · factor · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.06 | 005 · CSE + factor · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.07 | 006 · commute + factor · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.08 | 007 · CSE + commute + factor · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.09 | 008 · simplify · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.10 | 009 · CSE + simplify · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.11 | 010 · commute + simplify · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.12 | 011 · CSE + commute + simplify · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.13 | 012 · factor + simplify · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.14 | 013 · CSE + factor + simplify · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.15 | 014 · commute + factor + simplify · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.16 | 015 · CSE + commute + factor + simplify · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.17 | 016 · cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.18 | 017 · CSE + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.19 | 018 · commute + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.20 | 019 · CSE + commute + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.21 | 020 · factor + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.22 | 021 · CSE + factor + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.23 | 022 · commute + factor + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.24 | 023 · CSE + commute + factor + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.25 | 024 · simplify + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.26 | 025 · CSE + simplify + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.27 | 026 · commute + simplify + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.28 | 027 · CSE + commute + simplify + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.29 | 028 · factor + simplify + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.30 | 029 · CSE + factor + simplify + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.31 | 030 · commute + factor + simplify + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.32 | 031 · CSE + commute + factor + simplify + cost · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.33 | 032 · demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.34 | 033 · CSE + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.35 | 034 · commute + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.36 | 035 · CSE + commute + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.37 | 036 · factor + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.38 | 037 · CSE + factor + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.39 | 038 · commute + factor + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.40 | 039 · CSE + commute + factor + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.41 | 040 · simplify + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.42 | 041 · CSE + simplify + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.43 | 042 · commute + simplify + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.44 | 043 · CSE + commute + simplify + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.45 | 044 · factor + simplify + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.46 | 045 · CSE + factor + simplify + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.47 | 046 · commute + factor + simplify + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.48 | 047 · CSE + commute + factor + simplify + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.49 | 048 · cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.50 | 049 · CSE + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.51 | 050 · commute + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.52 | 051 · CSE + commute + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.53 | 052 · factor + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.54 | 053 · CSE + factor + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.55 | 054 · commute + factor + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.56 | 055 · CSE + commute + factor + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.57 | 056 · simplify + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.58 | 057 · CSE + simplify + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.59 | 058 · commute + simplify + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.60 | 059 · CSE + commute + simplify + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.61 | 060 · factor + simplify + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.62 | 061 · CSE + factor + simplify + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.63 | 062 · commute + factor + simplify + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.64 | 063 · CSE + commute + factor + simplify + cost + demand · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.65 | 064 · materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.66 | 065 · CSE + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.67 | 066 · commute + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.68 | 067 · CSE + commute + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.69 | 068 · factor + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.70 | 069 · CSE + factor + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.71 | 070 · commute + factor + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.72 | 071 · CSE + commute + factor + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.73 | 072 · simplify + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.74 | 073 · CSE + simplify + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.75 | 074 · commute + simplify + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.76 | 075 · CSE + commute + simplify + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.77 | 076 · factor + simplify + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.78 | 077 · CSE + factor + simplify + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.79 | 078 · commute + factor + simplify + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.80 | 079 · CSE + commute + factor + simplify + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.81 | 080 · cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.82 | 081 · CSE + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.83 | 082 · commute + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.84 | 083 · CSE + commute + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.85 | 084 · factor + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.86 | 085 · CSE + factor + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.87 | 086 · commute + factor + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.88 | 087 · CSE + commute + factor + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.89 | 088 · simplify + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.90 | 089 · CSE + simplify + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.91 | 090 · commute + simplify + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.92 | 091 · CSE + commute + simplify + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.93 | 092 · factor + simplify + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.94 | 093 · CSE + factor + simplify + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.95 | 094 · commute + factor + simplify + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.96 | 095 · CSE + commute + factor + simplify + cost + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.97 | 096 · demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.98 | 097 · CSE + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.99 | 098 · commute + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.100 | 099 · CSE + commute + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.101 | 100 · factor + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.102 | 101 · CSE + factor + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.103 | 102 · commute + factor + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.104 | 103 · CSE + commute + factor + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.105 | 104 · simplify + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.106 | 105 · CSE + simplify + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.107 | 106 · commute + simplify + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.108 | 107 · CSE + commute + simplify + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.109 | 108 · factor + simplify + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.110 | 109 · CSE + factor + simplify + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.111 | 110 · commute + factor + simplify + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.112 | 111 · CSE + commute + factor + simplify + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.113 | 112 · cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.114 | 113 · CSE + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.115 | 114 · commute + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.116 | 115 · CSE + commute + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.117 | 116 · factor + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.118 | 117 · CSE + factor + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.119 | 118 · commute + factor + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.120 | 119 · CSE + commute + factor + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.121 | 120 · simplify + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.122 | 121 · CSE + simplify + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.123 | 122 · commute + simplify + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.124 | 123 · CSE + commute + simplify + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.125 | 124 · factor + simplify + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.126 | 125 · CSE + factor + simplify + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.127 | 126 · commute + factor + simplify + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC54.128 | 127 · CSE + commute + factor + simplify + cost + demand + materialize · matched setup, proof, reuse and heap changes | Coordinator + implementation team | SC53 | Independent cross-review | verified | 6a57f06 | [Evidence](060-sc54.md) |
| SC55.01 | 000 · dense control · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.02 | 001 · CSE · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.03 | 002 · commute · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.04 | 003 · CSE + commute · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.05 | 004 · factor · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.06 | 005 · CSE + factor · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.07 | 006 · commute + factor · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.08 | 007 · CSE + commute + factor · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.09 | 008 · simplify · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.10 | 009 · CSE + simplify · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.11 | 010 · commute + simplify · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.12 | 011 · CSE + commute + simplify · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.13 | 012 · factor + simplify · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.14 | 013 · CSE + factor + simplify · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.15 | 014 · commute + factor + simplify · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.16 | 015 · CSE + commute + factor + simplify · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.17 | 016 · regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.18 | 017 · CSE + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.19 | 018 · commute + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.20 | 019 · CSE + commute + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.21 | 020 · factor + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.22 | 021 · CSE + factor + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.23 | 022 · commute + factor + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.24 | 023 · CSE + commute + factor + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.25 | 024 · simplify + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.26 | 025 · CSE + simplify + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.27 | 026 · commute + simplify + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.28 | 027 · CSE + commute + simplify + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.29 | 028 · factor + simplify + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.30 | 029 · CSE + factor + simplify + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.31 | 030 · commute + factor + simplify + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.32 | 031 · CSE + commute + factor + simplify + regroup cost + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.33 | 032 · demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.34 | 033 · CSE + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.35 | 034 · commute + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.36 | 035 · CSE + commute + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.37 | 036 · factor + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.38 | 037 · CSE + factor + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.39 | 038 · commute + factor + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.40 | 039 · CSE + commute + factor + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.41 | 040 · simplify + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.42 | 041 · CSE + simplify + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.43 | 042 · commute + simplify + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.44 | 043 · CSE + commute + simplify + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.45 | 044 · factor + simplify + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.46 | 045 · CSE + factor + simplify + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.47 | 046 · commute + factor + simplify + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.48 | 047 · CSE + commute + factor + simplify + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.49 | 048 · regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.50 | 049 · CSE + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.51 | 050 · commute + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.52 | 051 · CSE + commute + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.53 | 052 · factor + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.54 | 053 · CSE + factor + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.55 | 054 · commute + factor + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.56 | 055 · CSE + commute + factor + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.57 | 056 · simplify + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.58 | 057 · CSE + simplify + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.59 | 058 · commute + simplify + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.60 | 059 · CSE + commute + simplify + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.61 | 060 · factor + simplify + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.62 | 061 · CSE + factor + simplify + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.63 | 062 · commute + factor + simplify + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.64 | 063 · CSE + commute + factor + simplify + regroup cost + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.65 | 064 · materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.66 | 065 · CSE + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.67 | 066 · commute + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.68 | 067 · CSE + commute + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.69 | 068 · factor + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.70 | 069 · CSE + factor + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.71 | 070 · commute + factor + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.72 | 071 · CSE + commute + factor + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.73 | 072 · simplify + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.74 | 073 · CSE + simplify + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.75 | 074 · commute + simplify + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.76 | 075 · CSE + commute + simplify + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.77 | 076 · factor + simplify + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.78 | 077 · CSE + factor + simplify + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.79 | 078 · commute + factor + simplify + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.80 | 079 · CSE + commute + factor + simplify + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.81 | 080 · regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.82 | 081 · CSE + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.83 | 082 · commute + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.84 | 083 · CSE + commute + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.85 | 084 · factor + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.86 | 085 · CSE + factor + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.87 | 086 · commute + factor + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.88 | 087 · CSE + commute + factor + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.89 | 088 · simplify + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.90 | 089 · CSE + simplify + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.91 | 090 · commute + simplify + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.92 | 091 · CSE + commute + simplify + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.93 | 092 · factor + simplify + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.94 | 093 · CSE + factor + simplify + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.95 | 094 · commute + factor + simplify + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.96 | 095 · CSE + commute + factor + simplify + regroup cost + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.97 | 096 · demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.98 | 097 · CSE + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.99 | 098 · commute + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.100 | 099 · CSE + commute + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.101 | 100 · factor + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.102 | 101 · CSE + factor + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.103 | 102 · commute + factor + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.104 | 103 · CSE + commute + factor + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.105 | 104 · simplify + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.106 | 105 · CSE + simplify + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.107 | 106 · commute + simplify + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.108 | 107 · CSE + commute + simplify + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.109 | 108 · factor + simplify + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.110 | 109 · CSE + factor + simplify + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.111 | 110 · commute + factor + simplify + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.112 | 111 · CSE + commute + factor + simplify + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.113 | 112 · regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.114 | 113 · CSE + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.115 | 114 · commute + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.116 | 115 · CSE + commute + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.117 | 116 · factor + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.118 | 117 · CSE + factor + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.119 | 118 · commute + factor + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.120 | 119 · CSE + commute + factor + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.121 | 120 · simplify + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.122 | 121 · CSE + simplify + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.123 | 122 · commute + simplify + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.124 | 123 · CSE + commute + simplify + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.125 | 124 · factor + simplify + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.126 | 125 · CSE + factor + simplify + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.127 | 126 · commute + factor + simplify + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.128 | 127 · CSE + commute + factor + simplify + regroup cost + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.129 | 128 · affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.130 | 129 · CSE + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.131 | 130 · commute + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.132 | 131 · CSE + commute + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.133 | 132 · factor + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.134 | 133 · CSE + factor + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.135 | 134 · commute + factor + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.136 | 135 · CSE + commute + factor + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.137 | 136 · simplify + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.138 | 137 · CSE + simplify + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.139 | 138 · commute + simplify + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.140 | 139 · CSE + commute + simplify + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.141 | 140 · factor + simplify + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.142 | 141 · CSE + factor + simplify + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.143 | 142 · commute + factor + simplify + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.144 | 143 · CSE + commute + factor + simplify + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.145 | 144 · regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.146 | 145 · CSE + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.147 | 146 · commute + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.148 | 147 · CSE + commute + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.149 | 148 · factor + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.150 | 149 · CSE + factor + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.151 | 150 · commute + factor + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.152 | 151 · CSE + commute + factor + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.153 | 152 · simplify + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.154 | 153 · CSE + simplify + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.155 | 154 · commute + simplify + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.156 | 155 · CSE + commute + simplify + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.157 | 156 · factor + simplify + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.158 | 157 · CSE + factor + simplify + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.159 | 158 · commute + factor + simplify + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.160 | 159 · CSE + commute + factor + simplify + regroup cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.161 | 160 · demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.162 | 161 · CSE + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.163 | 162 · commute + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.164 | 163 · CSE + commute + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.165 | 164 · factor + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.166 | 165 · CSE + factor + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.167 | 166 · commute + factor + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.168 | 167 · CSE + commute + factor + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.169 | 168 · simplify + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.170 | 169 · CSE + simplify + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.171 | 170 · commute + simplify + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.172 | 171 · CSE + commute + simplify + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.173 | 172 · factor + simplify + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.174 | 173 · CSE + factor + simplify + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.175 | 174 · commute + factor + simplify + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.176 | 175 · CSE + commute + factor + simplify + demand + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.177 | 176 · regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.178 | 177 · CSE + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.179 | 178 · commute + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.180 | 179 · CSE + commute + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.181 | 180 · factor + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.182 | 181 · CSE + factor + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.183 | 182 · commute + factor + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.184 | 183 · CSE + commute + factor + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.185 | 184 · simplify + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.186 | 185 · CSE + simplify + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.187 | 186 · commute + simplify + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.188 | 187 · CSE + commute + simplify + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.189 | 188 · factor + simplify + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.190 | 189 · CSE + factor + simplify + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.191 | 190 · commute + factor + simplify + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.192 | 191 · CSE + commute + factor + simplify + regroup cost + demand · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.193 | 192 · materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.194 | 193 · CSE + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.195 | 194 · commute + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.196 | 195 · CSE + commute + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.197 | 196 · factor + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.198 | 197 · CSE + factor + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.199 | 198 · commute + factor + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.200 | 199 · CSE + commute + factor + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.201 | 200 · simplify + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.202 | 201 · CSE + simplify + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.203 | 202 · commute + simplify + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.204 | 203 · CSE + commute + simplify + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.205 | 204 · factor + simplify + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.206 | 205 · CSE + factor + simplify + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.207 | 206 · commute + factor + simplify + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.208 | 207 · CSE + commute + factor + simplify + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.209 | 208 · regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.210 | 209 · CSE + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.211 | 210 · commute + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.212 | 211 · CSE + commute + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.213 | 212 · factor + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.214 | 213 · CSE + factor + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.215 | 214 · commute + factor + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.216 | 215 · CSE + commute + factor + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.217 | 216 · simplify + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.218 | 217 · CSE + simplify + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.219 | 218 · commute + simplify + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.220 | 219 · CSE + commute + simplify + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.221 | 220 · factor + simplify + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.222 | 221 · CSE + factor + simplify + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.223 | 222 · commute + factor + simplify + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.224 | 223 · CSE + commute + factor + simplify + regroup cost + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.225 | 224 · demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.226 | 225 · CSE + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.227 | 226 · commute + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.228 | 227 · CSE + commute + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.229 | 228 · factor + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.230 | 229 · CSE + factor + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.231 | 230 · commute + factor + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.232 | 231 · CSE + commute + factor + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.233 | 232 · simplify + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.234 | 233 · CSE + simplify + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.235 | 234 · commute + simplify + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.236 | 235 · CSE + commute + simplify + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.237 | 236 · factor + simplify + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.238 | 237 · CSE + factor + simplify + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.239 | 238 · commute + factor + simplify + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.240 | 239 · CSE + commute + factor + simplify + demand + materialize + affine cost · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.241 | 240 · regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.242 | 241 · CSE + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.243 | 242 · commute + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.244 | 243 · CSE + commute + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.245 | 244 · factor + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.246 | 245 · CSE + factor + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.247 | 246 · commute + factor + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.248 | 247 · CSE + commute + factor + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.249 | 248 · simplify + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.250 | 249 · CSE + simplify + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.251 | 250 · commute + simplify + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.252 | 251 · CSE + commute + simplify + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.253 | 252 · factor + simplify + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.254 | 253 · CSE + factor + simplify + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.255 | 254 · commute + factor + simplify + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC55.256 | 255 · CSE + commute + factor + simplify + regroup cost + demand + materialize · planning, cold, reuse and heap | Coordinator + implementation team | SC54 | Independent cross-review | verified | 03c3ef6 | [Evidence](061-sc55.md) |
| SC56.01 | copies 128 n=12 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.02 | reversed 128 n=12 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.03 | shared 128 n=12 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.04 | grid 128 n=12 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.05 | cancel 128 n=12 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.06 | powers 128 n=12 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.07 | affine 128 n=12 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.08 | chain 128 n=12 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.09 | diamonds 128 n=12 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.10 | distinct 128 n=12 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.11 | copies 32 n=16 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.12 | reversed 32 n=16 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.13 | shared 32 n=16 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.14 | grid 32 n=16 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.15 | cancel 32 n=16 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.16 | powers 32 n=16 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.17 | affine 32 n=16 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.18 | chain 32 n=16 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.19 | diamonds 32 n=16 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
| SC56.20 | distinct 32 n=16 · cold, hot, ordinary | Coordinator + implementation team | SC55 | Independent cross-review | verified | 44324fc | [Evidence](062-sc56.md) |
