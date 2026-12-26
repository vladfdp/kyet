# jq -nRr -f production.jq production.tsv
def median:
  sort | (length / 2 | floor) as $h |
  if length % 2 == 0 then (.[$h-1] + .[$h]) / 2 else .[$h] end;
def rounded: . * 1000 | round / 1000;
def summary:
  if length != 32 or (map(.[2:4]) | sort) != [range(2) as $p | range(16) as $s | [$p,$s]]
    or any(.[]; .[4] != 131072 / pow(2;.[1]) or .[5] != 128 or any(.[6:][]; . <= 0))
  then error("invalid production measurements")
  else
    .[0][0:2] + [range(6;14) as $i |
       map(.[$i]/(if $i < 11 then .[4] else .[5] end)) | median | rounded] +
       [(map(.[6]/.[8]) | median | rounded),
        (map(.[7]/.[8]) | median | rounded),
        (map(.[9]/.[10]) | median | rounded),
        (map(.[12]/.[13]) | median | rounded)]
  end;
[inputs | split("\t") | select(.[0] != "bits") |
    if length != 14 then error("invalid row width") else map(tonumber) end] |
group_by(.[0:2]) |
(if env.MAX_LOG == "9" then 9 else 8 end) as $m_max |
if map(.[0][0:2]) != [(64,128) as $bits | range(2;$m_max+1) as $m | [$bits,$m]] then error("incomplete configurations")
else
  (["bits","log_n","mapped_ns","experimental_ns","prepared_ns","mapped_inv_ns",
    "prepared_inv_ns","prepare_ns","mapped_once_ns","prepared_once_ns","forward_ratio",
    "experimental_ratio","inverse_ratio","once_ratio"], (.[] | summary)) | @tsv
end
