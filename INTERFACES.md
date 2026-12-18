# Interfaces

What this repo produces that other ROMA repos read. Rules:
https://github.com/ROMAGroup/About/blob/main/working-across-repos.md

## Playtest report (`roma.playtest/1`)
- Version: 1.0.0 (schema string `roma.playtest/1`; a breaking change
  becomes `roma.playtest/2`, alongside 1 until readers move)
- What: the headless playtest's result ([docs/playtest.md](docs/playtest.md)),
  in two forms:
  1. A JSON report, `target/playtest.json`, kept 30 days as the CI
     artifact `playtest`.
  2. One GitHub Actions annotation from CI's `playtest` job, titled
     `roma.playtest/1`, whose message is one line of JSON with the
     headline numbers. Annotations can be read through GitHub's API
     (`GET /repos/{repo}/check-runs/{id}/annotations`), so readers need no
     artifact download. Level `error` when the result is `fail`, else
     `notice`.
- Where: `cargo run --release -p playtest -- --json FILE --annotate`
- Readers: AgentEvals' agent scoreboard reads the annotation (version 1).

`result` is `pass`, `warn` (nothing broke, something flagged) or `fail`.
Failure kinds: `physics`, `desync`, `crash`, `replay`, `stalls` (added
2026-12-18; `failure_counts` gained the key). Warning kinds:
`dominant-move`, `side-bias`, `stalls`, `unused-move`. Readers must
ignore keys they don't know.

Annotation message:

```json
{"schema":"roma.playtest/1","game":"driftlight","result":"warn","matches":1000,"replays":3,"failures":0,"failure_counts":{"crash":0,"desync":0,"physics":0,"replay":0,"stalls":0},"warnings":2,"warning_kinds":["dominant-move","unused-move"]}
```

Full report (shortened; `failures` and `warnings` list at most 50 items,
`failure_counts` is always complete):

```json
{
  "schema": "roma.playtest/1",
  "game": "driftlight",
  "commit": "3f2c...",
  "result": "fail",
  "matches": 1000,
  "ticks": 5188068,
  "replays": 3,
  "wall_seconds": 16.33,
  "failure_counts": {"crash": 0, "desync": 0, "physics": 1, "replay": 0, "stalls": 0},
  "failures": [
    {"kind": "physics", "source": "light-only vs mixed, seed 37", "tick": 912,
     "detail": "player 2: body (3.100, 7.200)..(3.900, 9.000) is inside a solid tile"}
  ],
  "warnings": [{"kind": "unused-move", "detail": "the bots never used place in 200 matches, so bot play does not test it"}],
  "baseline": {"matches": 200, "p1_wins": 83, "p2_wins": 108, "undecided": 9, "p1_win_interval": [0.367, 0.505]},
  "moves": {"light": {"swings": 10931, "hits": 9071, "damage": 54426.0, "kos": 497},
            "heavy": {"swings": 5360, "hits": 1452, "damage": 20328.0, "kos": 209},
            "falls": 33, "dodges": 726, "jumps": 51621, "dug": 560, "placed": 0},
  "single_move": [
    {"policy": "light-only", "against": "mixed", "matches": 200, "wins": 138, "losses": 39,
     "undecided": 23, "win_rate": 0.780, "interval": [0.713, 0.834], "dominant": true}
  ]
}
```

### Changes
- 1.0.0: first version.
