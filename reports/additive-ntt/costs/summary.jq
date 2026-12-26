# jq -nRr -f summary.jq forward.tsv reverse.tsv

def median:
  sort | length as $n | if $n == 0 then error("empty sample")
  elif $n % 2 == 1 then .[$n/2|floor]
  else (.[$n/2-1] + .[$n/2]) / 2 end;

(["workload","bits","points","workers","samples","baseline_ns","candidate_ns","paired_speedup","quartile_1","quartile_3"] | @tsv),
([inputs | split("\t") | select(.[0] != "workload") |
  {key: [.[0], (.[1:4][] | tonumber)], before: (.[6]|tonumber), after: (.[7]|tonumber)}]
  | group_by(.key)[] | . as $samples
  | map(.before/.after) | sort
  | ($samples[0].key + [length, ($samples | map(.before) | median), ($samples | map(.after) | median),
     (median*1000|round/1000), (.[length/4|floor]*1000|round/1000), (.[3*length/4|floor]*1000|round/1000)]) | @tsv)
