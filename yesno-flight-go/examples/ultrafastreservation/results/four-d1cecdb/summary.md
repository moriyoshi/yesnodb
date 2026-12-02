# All four backends (yesno d1cecdb)

## Capacity: onsale-spike · direct

| Backend | Highest rate kept up (sessions/s/event) |
|---|---|
| yesnodb | 1500 |
| PostgreSQL | 300 |
| MySQL | 300 |
| SQLite | none tested |

| Backend | Peak | Seats sold | Hold p50 | Hold p99 | Confirm p50 | Confirm p99 | Errors | Kept up | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 300 | 16360 | 2.5 ms | 4.0 ms | 2.5 ms | 4.2 ms | 0 | yes | yes |
| yesnodb | 1500 | 70600 | 2.3 ms | 5.7 ms | 2.6 ms | 6.9 ms | 0 | yes | yes |
| PostgreSQL | 300 | 16364 | 2.5 ms | 4.1 ms | 2.5 ms | 4.3 ms | 0 | yes | yes |
| PostgreSQL | 1500 | 67622 | 2.0 s | 16 s | 1.0 s | 15 s | 0 | – | yes |
| MySQL | 300 | 16361 | 4.3 ms | 9.1 ms | 4.0 ms | 8.2 ms | 0 | yes | yes |
| MySQL | 1500 | 23697 | 28 s | 30 s | 783 ms | 30 s | 35004 | – | yes |
| SQLite | 300 | 6839 | 14 s | 30 s | 9.9 s | 30 s | 2606 | – | yes |
| SQLite | 1500 | 4797 | 30 s | 30 s | 21 s | 30 s | 33982 | – | yes |

## onsale-spike · 300 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 7944 | 684 | 16360 | 2.5 ms | 4.0 ms | 4.2 ms | 0 | 0 | yes |
| PostgreSQL | 7944 | 688 | 16364 | 2.5 ms | 4.1 ms | 4.3 ms | 0 | 0 | yes |
| MySQL | 7943 | 685 | 16361 | 4.3 ms | 9.1 ms | 8.2 ms | 0 | 0 | yes |
| SQLite | 5976 | 420 | 6839 | 14 s | 30 s | 30 s | 2606 | 0 | yes |

## onsale-spike · 1500 sessions/s per event · direct

| Backend | Holds ok | Holds/s peak | Seats sold | Hold p50 | Hold p99 | Confirm p99 | Errors | Oversold | Verified |
|---|---|---|---|---|---|---|---|---|---|
| yesnodb | 34013 | 3151 | 70600 | 2.3 ms | 5.7 ms | 6.9 ms | 0 | 0 | yes |
| PostgreSQL | 33594 | 1900 | 67622 | 2.0 s | 16 s | 15 s | 0 | 0 | yes |
| MySQL | 17935 | 1403 | 23697 | 28 s | 30 s | 30 s | 35004 | 0 | yes |
| SQLite | 9620 | 612 | 4797 | 30 s | 30 s | 30 s | 33982 | 0 | yes |

