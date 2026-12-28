#!/usr/bin/env bash
# Transport only. Use a new private output directory outside the repository.
set -euo pipefail
umask 077
id=${1:?node ID}
out=${2:?new absolute directory}
[[ "$id" =~ ^[BRCVP][0-9]{2}$ && "$out" == /* && ! -e "$out" && ! -L "$out" ]] || exit 2
base=$(cd "$(dirname "$0")" && pwd -P)
IFS=$'\t' read -r node primary challenge < <(grep -F "$id"$'\t' "$base/QUERIES.tsv")
[[ "$node" = "$id" && -n "$primary" && -n "$challenge" ]]
mkdir -- "$out"
out=$(cd "$out" && pwd -P)
cd "$out"
# The service reads its own installed catalog and does not run any simulation.
cosmo-lab portfolio status > status.json
cosmo-lab portfolio list > list.json
pid=$(jq -er '[.projects[]|select(.name=="MetroFlow")]|if length==1 then .[0].id else error("ambiguous project") end' list.json)
[[ $pid =~ ^[A-Za-z0-9_-]+$ ]]
cosmo-lab portfolio project "$pid" > project.json
cosmo-lab science project "$pid" > science.json
# Keep retrieval independent of the final receipt check.
(
 cd "$HOME/cosmo_lab"
 coproc WIKI { cosmo-wiki-mcp; }
 wpid=$WIKI_PID
 exec {rd}<&"${WIKI[0]}"
 exec {wr}>&"${WIKI[1]}"
 rpc(){
   local n=$1 json=$2 reply
   printf '%s\n' "$json" >&"$wr"
   while IFS= read -r -t 45 -u "$rd" reply;do
     if jq -e --argjson n "$n" '.id==$n' <<<"$reply" >/dev/null;then
       printf '%s\n' "$reply" > "$out/rpc-$n.json"
       jq -e '(.error==null) and (.result.isError!=true)' <<<"$reply" >/dev/null
       return
     fi
   done
   echo "wiki RPC $n missing" >&2
   return 1
 }
 rpc 1 '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"q17","version":"1"}}}'
 printf '%s\n' '{"jsonrpc":"2.0","method":"notifications/initialized"}' >&"$wr"
 rpc 2 '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"wiki_status","arguments":{"rebuild":false,"warm":false}}}'
 i=2
 for term in "$primary" "$challenge";do
   for name in wiki_search wiki_context_pack;do
      i=$((i+1))
      rpc "$i" "$(jq -nc --arg q "$term" --arg op "$name" --argjson i "$i" '{jsonrpc:"2.0",id:$i,method:"tools/call",params:{name:$op,arguments:{query:$q,mode:"bm25",k:8}}}')"
      jq -e '.result.content[0].text | fromjson | select(.query!=null)' "$out/rpc-$i.json" >"$out/wiki-$i.json"
   done
 done
 exec {wr}>&-
 origfd=${WIKI[1]}
 exec {origfd}>&-
 wait "$wpid"
)
jq -e -s --arg id "$pid" '
 .[0] as $s | .[2].project as $p | .[3] as $r |
 ($p.name=="MetroFlow" and $p.id==$id and $r.id==$id and
  ($s.ledger.head|type=="string") and ($s.snapshot|type=="string") and
  ($r.record_sha256|type=="string") and ($r.run|type=="string") and
  $p.control.science.record_sha256==$r.record_sha256 and
  $p.control.science.run==$r.run and
  all(.[0:3][]; .stale==false and .science_health.stale==false and
   .science_health.source_verified==true and .science_health.run==$r.run and
   .ledger.head==$s.ledger.head and .snapshot==$s.snapshot))
' status.json list.json project.json science.json > matched.txt
sha256sum -- *.json matched.txt > transport.sha256
printf 'node=%s id=%s metadata_matched=true science_accepted=false\n' "$id" "$pid"
