# jq -nRrf summary.jq ascending.tsv descending.tsv > summary.tsv
# Pass --arg best yes to keep only the fastest external time for each exact domain.
def domain:
  if .[0] == "p3-bits" then "bits"
  elif .[0] == "p3-binius" then "binius"
  elif (.[0] | startswith("p3-tower-")) then "tower"
  elif (.[0] | startswith("binius64-") and (startswith("binius64-p3-") | not))
    then "binius"
  else "cantor" end;
def median:
  sort | (length / 2 | floor) as $i |
  if length % 2 == 0 then (.[$i-1] + .[$i]) / 2 else .[$i] end;
def rounded: . * 1000 | round / 1000;
def record:
  split("\t") |
  if length != 12 then error("expected 12 columns")
  elif .[0] == "external" then empty
  else {key:.[0:7], pair:(.[7]|tonumber), first:(.[8]|tonumber),
        iters:(.[9]|tonumber), peer:(.[10]|tonumber), local:(.[11]|tonumber),
        file:input_filename}
  end;
def summarize:
  .[0].key as $key |
  if (group_by(.file) | length != 2 or any(.[]; map(.pair) != [range(1;11)]))
     or (group_by(.pair) | any(.[]; (map(.first) | sort) != [0,1]))
     or (map(.iters) | unique | length) != 1
     or any(.[]; .iters <= 0 or .peer <= 0 or .local <= 0)
  then error("incomplete or inconsistent pairs for \($key)")
  else
    (map(.peer / .local) | sort) as $ratios |
    $key + [length,
            (map(.peer / .iters) | median | rounded),
            (map(.local / .iters) | median | rounded),
            ($ratios | median | rounded),
            ($ratios[:10] | median | rounded),
            ($ratios[10:] | median | rounded)]
  end;

[inputs | record] | group_by(.key) |
(map(.[0].key[1]) | unique) as $workers |
if ($workers == ["1"] and (
      (length == 272 and all(.[]; .[0].key[0] | (endswith("-public") or . == "p3-binius") | not))
      or (length == 64 and (map(.[0].key[0]) | unique |
           . == ["p3-tower-lch","p3-tower-poly"]
           or . == ["p3-tower-lch-public","p3-tower-poly-public"]))
      or (length == 16 and (map(.[0].key[0]) | unique |
           . == ["binius64-1x","binius64-2x","binius64-4x","p3-binius"]))))
   or ($workers == ["4","8"] and length == 112) then
  map(summarize) |
  if $ARGS.named.best == "yes" then
    group_by([domain] + .[1:7]) | map(min_by(.[8]))
  else . end |
  sort_by([domain, (.[1:6][] | tonumber), .[6], .[0]]) |
  (["external","workers","bits","log_rows","width","shifted","op","pairs","external_ns",
    "kyet_ns","speedup","q1","q3"], .[]) | @tsv
else error("expected 272 serial, 112 parallel, 64 tower or 16 Binius control cases") end
