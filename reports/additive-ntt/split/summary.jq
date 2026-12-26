# jq -Rnr --argjson rounds 11 -f summary.jq matrix-{a,b}.tsv
def quantile($p):
  sort | ((length-1)*$p) as $i |
  .[$i|floor]+((.[$i|ceil]-.[$i|floor])*($i-($i|floor)));
def med: quantile(0.5);
def rounded: (. * 10000 | round) / 10000;
def row:
  split("\t") | if length != 10 then error("incomplete TSV line") else . end |
  {bits:.[0]|tonumber, points:.[1]|tonumber, shift:.[2]|tonumber, method:.[3],
   bytes:.[4]|tonumber, setup:.[5]|tonumber, round:.[6]|tonumber, first:.[7]|tonumber,
   base:.[8]|tonumber, run:.[9]|tonumber} | .ratio=(.base/.run);
[inputs | select(startswith("bits\t") | not) | row | .file=input_filename]
| group_by(.bits,.points,.shift,.method)
| if length == 0 then error("no timings") else . end
| (["bits","points","shifted","method","bytes","samples","setup_ns","baseline_ns","candidate_ns",
    "speedup","q25","q75","a","b"]|@tsv),
  (.[] |
   (group_by(.file) | sort_by(.[0].file)) as $passes |
   if (($passes|length)!=2 or (map(.bytes)|unique|length)!=1 or
       any($passes[]; (map(.round)|sort)!=[range($rounds)] or (map(.setup)|unique|length)!=1) or
       any(group_by(.round)[]; (map(.first)|sort)!=[0,1]) or
       any(.[]; .run<=0 or .base<=0))
   then error("missing, duplicate or unpaired data for \(.[0])") else . end |
   [.[0].bits, .[0].points, .[0].shift, .[0].method, .[0].bytes, length,
    (map(.setup)|med), (map(.base)|med), (map(.run)|med),
    (map(.ratio)|(med, quantile(0.25), quantile(0.75))|rounded),
    ($passes[] | map(.ratio)|med|rounded)] | @tsv)
