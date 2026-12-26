# jq -nRr -f summary.jq /path/to/campaign/*-[01].tsv
def median:
  sort | (length / 2 | floor) as $h |
  if length % 2 == 0 then (.[$h-1] + .[$h]) / 2 else .[$h] end;
def rounded: . * 1000 | round / 1000;
def sample:
  split("\t") |
  if length != 11 then error("incorrect row width")
  elif .[0] == "bits" then empty
  else {key: [(.[0:3][]|tonumber), .[3:6][]], i:(.[6]|tonumber), first:(.[7]|tonumber),
        reps:(.[8]|tonumber), base:(.[9]|tonumber), probe:(.[10]|tonumber), file:input_filename}
  end;
def summarize:
  .[0].key as $key |
  if length != 22 or (group_by(.file) | length != 2 or any(.[]; map(.i) != [range(11)]))
     or (group_by(.i) | any(.[]; (map(.first) | sort) != [0,1]))
     or (map(.reps) | unique | length) != 1
     or any(.[]; .reps <= 0 or .base <= 0 or .probe <= 0)
  then error("invalid samples for \($key)")
  else
    (map(.base/.probe) | sort) as $ratios |
    $key + [length, .[0].reps, (map(.base / .reps) | median | rounded),
            (map(.probe / .reps) | median | rounded),
            ($ratios | median | rounded),
            ($ratios[:11] | median | rounded), ($ratios[11:] | median | rounded)]
  end;
[inputs | sample] | group_by(.key) |
if length != 470 then error("expected 470 cases")
else
  (["bits","log_n","width","coordinates","shift","method","pairs","repeats","baseline_ns",
    "candidate_ns","speedup","q1","q3"], (.[] | summarize)) | @tsv
end
