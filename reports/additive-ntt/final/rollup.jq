# jq -nRr -f rollup.jq *-best.tsv
# Compare like-for-like ordered domains. Binius64's own chain is a separate control.
def group:
  if .[0] | startswith("p3-tower-") then "tower"
  elif .[0] == "p3-bits" then "bits"
  elif .[0] | test("^binius64-[124]x$") then "binius"
  elif .[6] == "fresh-forward" then "fresh"
  elif .[6] | endswith("-4x") then "encoding"
  else "cantor" end;
def median:
  sort | (length / 2 | floor) as $i |
  if length % 2 == 0 then (.[$i-1] + .[$i]) / 2 else .[$i] end;
def rounded: . * 10000 | round / 10000;

(["build","workers","domain_or_workflow","bits","width","cases","wins","q1_above_1","q3_below_1","median","min","max"] | @tsv),
([inputs | split("\t") | select(.[0] != "external") |
  {key:[(input_filename|split("/")|last|split("-")|first),(.[1]|tonumber),group,(.[2]|tonumber),(.[4]|tonumber)],
   ratio:(.[10]|tonumber),q1:(.[11]|tonumber),q3:(.[12]|tonumber)}]
 | group_by(.key)[] | (map(.ratio)) as $r |
 (.[0].key + [length, (map(select(.ratio>1))|length), (map(select(.q1>1))|length),
   (map(select(.q3<1))|length), ($r | median | rounded), ($r|min), ($r|max)]) | @tsv)
