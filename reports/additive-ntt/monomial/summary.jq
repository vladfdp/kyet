# jq -nRr -f summary.jq forward.tsv reverse.tsv

def median:
  sort | length as $n | if $n == 0 then error("empty sample")
  elif $n % 2 == 1 then .[$n/2|floor]
  else (.[$n/2-1] + .[$n/2]) / 2 end;

(["log_size","inverse","cut","samples","library_ns","candidate_ns","paired_speedup","q1","q3"] | @tsv),
([inputs | split("\t") | select(.[0] != "log_size") |
  {key: [(.[0]|tonumber), .[1], (.[2]|tonumber)], sample:(.[3]|tonumber),
   before: (.[4]|tonumber), after: (.[5]|tonumber), file:input_filename}]
  | group_by(.key) | if length != 70 then error("expected 70 cases") else .[] end
  | if length != 22 or (group_by(.file) | length != 2 or any(.[]; map(.sample) != [range(11)]))
      then error("missing samples") else . end | . as $samples
  | map(.before/.after) | sort
  | ($samples[0].key + [length, ($samples | map(.before) | median), ($samples | map(.after) | median),
     (median*1000|round/1000), (.[5]*1000|round/1000), (.[16]*1000|round/1000)]) | @tsv)
